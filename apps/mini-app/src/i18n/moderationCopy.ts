/**
 * DEV-33 S3 Bilingual (RU / EN) Moderation Signals, Measures & Effective Permissions Copy.
 *
 * Strictly zero Cyrillic characters in `MODERATION_COPY.en` and zero untranslated keys.
 */
import type { Locale } from "./index";

export interface ModerationCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly goEntryControlBtn: string;
  readonly resourceLabel: string;
  readonly loadingMessage: string;
  readonly forbiddenTitle: string;
  readonly forbiddenBody: string;
  readonly readOnlyNotice: string;
  readonly resourceMeta: {
    readonly botAdminLabel: string;
    readonly canRestrictLabel: string;
    readonly policyVersionLabel: string;
    readonly yes: string;
    readonly no: string;
  };
  readonly signalKinds: {
    readonly ALL: string;
    readonly TELEGRAM_BOT_FLAG: string;
    readonly CONFIRMED_VIOLATION: string;
    readonly SUSPICION: string;
    readonly UNKNOWN_OBSERVATION: string;
  };
  readonly evidenceBases: {
    readonly TELEGRAM_IS_BOT_TRUE: string;
    readonly CONFIRMED_SPAM_EVENT: string;
    readonly CONFIRMED_ABUSE_EVENT: string;
    readonly HEURISTIC_PATTERN: string;
    readonly INCOMPLETE_EVENT_LOG: string;
    readonly NAME_SCRIPT_ONLY: string;
    readonly LANGUAGE_ONLY: string;
    readonly SILENCE_ONLY: string;
    readonly MISSING_MEMBERSHIP_ROW: string;
  };
  readonly causes: {
    readonly ONBOARDING: string;
    readonly SPAM: string;
    readonly ABUSE: string;
    readonly MANUAL: string;
    readonly EXTERNAL_MANUAL_DENY: string;
  };
  readonly effectiveStates: {
    readonly UNRESTRICTED: string;
    readonly RESTRICTED: string;
    readonly UNKNOWN_EXTERNAL: string;
  };
  readonly readbackStates: {
    readonly NONE: string;
    readonly CONFIRMED: string;
    readonly ABSENT: string;
    readonly UNKNOWN: string;
  };
  readonly signals: {
    readonly heading: string;
    readonly subtitle: string;
    readonly filterLabel: string;
    readonly emptyList: string;
    readonly botProvedYes: string;
    readonly botProvedNo: string;
    readonly violationProvedYes: string;
    readonly violationProvedNo: string;
    readonly provenanceLabel: string;
    readonly basisLabel: string;
    readonly observedAtLabel: string;
    readonly watermarkAtLabel: string;
    readonly formHeading: string;
    readonly subjectLabel: string;
    readonly kindLabel: string;
    readonly basisFieldLabel: string;
    readonly summaryLabel: string;
    readonly summaryPlaceholder: string;
    readonly submitBtn: string;
    readonly submittingBtn: string;
  };
  readonly measures: {
    readonly heading: string;
    readonly subtitle: string;
    readonly emptyList: string;
    readonly formHeading: string;
    readonly subjectLabel: string;
    readonly causeLabel: string;
    readonly untilLabel: string;
    readonly reasonLabel: string;
    readonly reasonPlaceholder: string;
    readonly applyBtn: string;
    readonly applyingBtn: string;
    readonly liftBtn: string;
    readonly liftingBtn: string;
    readonly stateInForce: string;
    readonly stateLifted: string;
    readonly stateExpired: string;
    readonly expiresLabel: string;
    readonly operationLabel: string;
  };
  readonly effective: {
    readonly heading: string;
    readonly subtitle: string;
    readonly subjectLabel: string;
    readonly refreshBtn: string;
    readonly emptySubjects: string;
    readonly stateLabel: string;
    readonly dimensionsHeading: string;
    readonly sendMessagesLabel: string;
    readonly sendMediaLabel: string;
    readonly joinLabel: string;
    readonly allowed: string;
    readonly blocked: string;
    readonly blockingCausesLabel: string;
    readonly liftedCausesLabel: string;
    readonly expiredCausesLabel: string;
    readonly noneLabel: string;
    readonly deferredFlagLabel: string;
    readonly deferredYes: string;
    readonly deferredNo: string;
    readonly externalReadbackLabel: string;
    readonly externalControlHeading: string;
    readonly externalStateLabel: string;
    readonly externalReasonLabel: string;
    readonly externalReasonPlaceholder: string;
    readonly externalSetBtn: string;
    readonly auditHeading: string;
    readonly auditEmpty: string;
  };
  readonly feedback: {
    readonly signalRecorded: string;
    readonly restrictionApplied: string;
    readonly restrictionLifted: string;
    readonly externalFactUpdated: string;
    readonly effectiveRefreshed: string;
  };
  readonly errors: {
    readonly offlineReadOnly: string;
    readonly invalidSignalEvidenceBasis: string;
    readonly invalidTelegramBotFlag: string;
    readonly basicGroupUnsupported: string;
    readonly versionConflict: string;
    readonly invalidState: string;
    readonly forbiddenAction: string;
    readonly genericActionError: string;
  };
  readonly announcements: {
    readonly loadedPrefix: string;
    readonly signalRecorded: string;
    readonly restrictionApplied: string;
    readonly restrictionLifted: string;
    readonly externalFactUpdated: string;
  };
}

export const MODERATION_COPY: Record<Locale, ModerationCopy> = {
  ru: {
    title: "Модерация: сигналы, меры и эффективные права",
    subtitle:
      "Разделение флага Telegram bot, подтверждённых нарушений, подозрений и пробелов наблюдения. Изолированные причины ограничений и честный внешний readback.",
    refreshBtn: "Обновить",
    goEntryControlBtn: "Контроль входа",
    resourceLabel: "Пространство модерации",
    loadingMessage: "Загружаем сигналы модерации, ограничения и эффективные права…",
    forbiddenTitle: "Доступ к разделу модерации запрещён",
    forbiddenBody:
      "У текущей роли нет права просмотра модерации и сигналов в этом проекте.",
    readOnlyNotice:
      "Режим только для чтения: вы можете просматривать сигналы, меры и расчёт эффективных прав, но применение и снятие мер требуют права ограничения.",
    resourceMeta: {
      botAdminLabel: "Бот администратор",
      canRestrictLabel: "Право ограничивать",
      policyVersionLabel: "Версия политики ресурса",
      yes: "Да",
      no: "Нет",
    },
    signalKinds: {
      ALL: "Все сигналы",
      TELEGRAM_BOT_FLAG: "Флаг бота Telegram (is_bot)",
      CONFIRMED_VIOLATION: "Подтверждённое нарушение",
      SUSPICION: "Подозрение (не доказано)",
      UNKNOWN_OBSERVATION: "Неизвестное наблюдение",
    },
    evidenceBases: {
      TELEGRAM_IS_BOT_TRUE: "Telegram user.is_bot=true",
      CONFIRMED_SPAM_EVENT: "Подтверждённое событие спама",
      CONFIRMED_ABUSE_EVENT: "Подтверждённое злоупотребление",
      HEURISTIC_PATTERN: "Эвристический паттерн",
      INCOMPLETE_EVENT_LOG: "Неполный журнал событий",
      NAME_SCRIPT_ONLY: "Только имя/алфавит (не доказательство)",
      LANGUAGE_ONLY: "Только язык (не доказательство)",
      SILENCE_ONLY: "Только молчание (не доказательство)",
      MISSING_MEMBERSHIP_ROW: "Нет строки участия (не доказательство)",
    },
    causes: {
      ONBOARDING: "Онбординг",
      SPAM: "Спам",
      ABUSE: "Злоупотребление",
      MANUAL: "Ручная мера",
      EXTERNAL_MANUAL_DENY: "Внешнее ограничение Telegram",
    },
    effectiveStates: {
      UNRESTRICTED: "Без ограничений",
      RESTRICTED: "Ограничен",
      UNKNOWN_EXTERNAL: "Неизвестно во внешнем Telegram",
    },
    readbackStates: {
      NONE: "Нет внешнего факта",
      CONFIRMED: "Подтверждено в Telegram",
      ABSENT: "Отсутствует в Telegram",
      UNKNOWN: "Неизвестно (UNKNOWN)",
    },
    signals: {
      heading: "Сигналы и наблюдения",
      subtitle:
        "Имя, язык, молчание или отсутствие строки никогда не доказывают статус бота или нарушение.",
      filterLabel: "Фильтр типа сигнала",
      emptyList: "По выбранному фильтру сигналов пока нет.",
      botProvedYes: "Бот доказан (is_bot)",
      botProvedNo: "Бот не доказан",
      violationProvedYes: "Нарушение доказано",
      violationProvedNo: "Нарушение не доказано",
      provenanceLabel: "Источник",
      basisLabel: "Основание",
      observedAtLabel: "Наблюдение",
      watermarkAtLabel: "Отсечка",
      formHeading: "Зафиксировать сигнал",
      subjectLabel: "Субъект",
      kindLabel: "Тип сигнала",
      basisFieldLabel: "Основание доказательства",
      summaryLabel: "Описание сигнала",
      summaryPlaceholder: "Краткое описание наблюдения или события",
      submitBtn: "Записать сигнал",
      submittingBtn: "Сохраняем…",
    },
    measures: {
      heading: "Ручные меры и ограничения",
      subtitle:
        "Снятие одной меры (например MANUAL или ONBOARDING) никогда не снимает независимые санкции SPAM или ABUSE.",
      emptyList: "Для выбранного ресурса ограничений пока нет.",
      formHeading: "Применить ограничение",
      subjectLabel: "Субъект",
      causeLabel: "Причина ограничения",
      untilLabel: "Действует до (UTC RFC3339)",
      reasonLabel: "Обоснование меры",
      reasonPlaceholder: "Укажите причину ограничения",
      applyBtn: "Применить ограничение",
      applyingBtn: "Применяем…",
      liftBtn: "Снять ограничение",
      liftingBtn: "Снимаем…",
      stateInForce: "Действует (IN_FORCE)",
      stateLifted: "Снято (LIFTED)",
      stateExpired: "Истекло (EXPIRED)",
      expiresLabel: "Истекает",
      operationLabel: "Операция",
    },
    effective: {
      heading: "Комбинированные эффективные права",
      subtitle:
        "Объединяет все активные причины (ONBOARDING, SPAM, ABUSE, MANUAL) и внешний readback Telegram без ложного повышения прав при UNKNOWN.",
      subjectLabel: "Выберите субъекта",
      refreshBtn: "Пересчитать права",
      emptySubjects: "Нет субъектов для расчёта эффективных прав.",
      stateLabel: "Итоговое состояние",
      dimensionsHeading: "Разрешения по измерениям",
      sendMessagesLabel: "Отправка сообщений",
      sendMediaLabel: "Отправка медиа",
      joinLabel: "Вступление",
      allowed: "Разрешено",
      blocked: "Ограничено",
      blockingCausesLabel: "Активные блокирующие причины",
      liftedCausesLabel: "Снятые причины",
      expiredCausesLabel: "Истёкшие причины",
      noneLabel: "Нет",
      deferredFlagLabel: "Повышение прав отложено (raise_rights_deferred)",
      deferredYes: "Да — внешний статус UNKNOWN, права не повышаются автоматически",
      deferredNo: "Нет",
      externalReadbackLabel: "Внешний readback Telegram",
      externalControlHeading: "Зафиксировать внешний факт readback",
      externalStateLabel: "Статус внешнего readback",
      externalReasonLabel: "Комментарий readback",
      externalReasonPlaceholder: "Например: зафиксировано ручное ограничение в Telegram",
      externalSetBtn: "Сохранить внешний факт",
      auditHeading: "Журнал аудита модерации",
      auditEmpty: "Записей аудита пока нет.",
    },
    feedback: {
      signalRecorded: "Сигнал модерации записан в журнал наблюдений.",
      restrictionApplied: "Ограничение применено и поставлено в очередь синхронизации.",
      restrictionLifted:
        "Выбранное ограничение снято. Независимые санкции других причин сохранены.",
      externalFactUpdated:
        "Внешний факт readback обновлён; эффективные права пересчитаны.",
      effectiveRefreshed: "Эффективные права пересчитаны с сервера.",
    },
    errors: {
      offlineReadOnly:
        "Автономный режим: запись сигналов, применение/снятие мер и обновление внешних фактов отключены.",
      invalidSignalEvidenceBasis:
        "Отклонено сервером: слабое основание (имя, язык, молчание или отсутствие строки) нельзя использовать для доказательства бота или нарушения.",
      invalidTelegramBotFlag:
        "Отклонено сервером: флаг telegram_is_bot допустим только для сигнала TELEGRAM_BOT_FLAG с основанием TELEGRAM_IS_BOT_TRUE.",
      basicGroupUnsupported:
        "Базовая группа Telegram не поддерживает детальные ограничения прав участников (409).",
      versionConflict:
        "Конфликт версий (VERSION_CONFLICT). Загружены актуальные данные с сервера.",
      invalidState:
        "Действие недопустимо в текущем состоянии ресурса или ограничения (409).",
      forbiddenAction: "У текущей роли нет права выполнять это действие модерации (403).",
      genericActionError: "Не удалось выполнить операцию модерации. Проверьте данные и права.",
    },
    announcements: {
      loadedPrefix: "Экран модерации обновлён. Сигналов:",
      signalRecorded: "Сигнал модерации записан.",
      restrictionApplied: "Ограничение применено.",
      restrictionLifted: "Ограничение снято.",
      externalFactUpdated: "Внешний факт обновлён.",
    },
  },
  en: {
    title: "Moderation: Signals, Measures & Effective Rights",
    subtitle:
      "Separates Telegram bot flags, confirmed violations, suspicions, and observation gaps. Isolates restriction causes and preserves honest external readback.",
    refreshBtn: "Refresh",
    goEntryControlBtn: "Entry Control",
    resourceLabel: "Moderation space",
    loadingMessage: "Loading moderation signals, restrictions, and effective permissions…",
    forbiddenTitle: "Access to moderation workspace denied",
    forbiddenBody:
      "Your current role does not hold permission to view moderation signals or restrictions in this project.",
    readOnlyNotice:
      "Read-only mode: you can inspect signals, restrictions, and effective rights, while applying or lifting measures requires restrict permission.",
    resourceMeta: {
      botAdminLabel: "Bot admin",
      canRestrictLabel: "Can restrict",
      policyVersionLabel: "Resource policy version",
      yes: "Yes",
      no: "No",
    },
    signalKinds: {
      ALL: "All signals",
      TELEGRAM_BOT_FLAG: "Telegram bot flag (is_bot)",
      CONFIRMED_VIOLATION: "Confirmed violation",
      SUSPICION: "Suspicion (unproved)",
      UNKNOWN_OBSERVATION: "Unknown observation",
    },
    evidenceBases: {
      TELEGRAM_IS_BOT_TRUE: "Telegram user.is_bot=true",
      CONFIRMED_SPAM_EVENT: "Confirmed spam event",
      CONFIRMED_ABUSE_EVENT: "Confirmed abuse event",
      HEURISTIC_PATTERN: "Heuristic pattern",
      INCOMPLETE_EVENT_LOG: "Incomplete event log",
      NAME_SCRIPT_ONLY: "Name/script only (non-evidentiary)",
      LANGUAGE_ONLY: "Language only (non-evidentiary)",
      SILENCE_ONLY: "Silence only (non-evidentiary)",
      MISSING_MEMBERSHIP_ROW: "Missing membership row (non-evidentiary)",
    },
    causes: {
      ONBOARDING: "Onboarding",
      SPAM: "Spam",
      ABUSE: "Abuse",
      MANUAL: "Manual measure",
      EXTERNAL_MANUAL_DENY: "External Telegram restriction",
    },
    effectiveStates: {
      UNRESTRICTED: "Unrestricted",
      RESTRICTED: "Restricted",
      UNKNOWN_EXTERNAL: "Unknown external Telegram state",
    },
    readbackStates: {
      NONE: "No external fact",
      CONFIRMED: "Confirmed in Telegram",
      ABSENT: "Absent in Telegram",
      UNKNOWN: "Unknown (UNKNOWN)",
    },
    signals: {
      heading: "Signals & Observations",
      subtitle:
        "Name/script, language, silence, or a missing membership row never proves bot status or a violation.",
      filterLabel: "Filter by signal kind",
      emptyList: "No signals match the selected filter yet.",
      botProvedYes: "Bot proved (is_bot)",
      botProvedNo: "Bot not proved",
      violationProvedYes: "Violation proved",
      violationProvedNo: "Violation not proved",
      provenanceLabel: "Provenance",
      basisLabel: "Evidence basis",
      observedAtLabel: "Observed",
      watermarkAtLabel: "Watermark",
      formHeading: "Record signal",
      subjectLabel: "Subject",
      kindLabel: "Signal kind",
      basisFieldLabel: "Evidence basis",
      summaryLabel: "Signal summary",
      summaryPlaceholder: "Concise observation or event summary",
      submitBtn: "Record signal",
      submittingBtn: "Saving…",
    },
    measures: {
      heading: "Manual Measures & Restrictions",
      subtitle:
        "Lifting a single restriction (such as MANUAL or ONBOARDING) never lifts independent SPAM or ABUSE sanctions.",
      emptyList: "No restrictions recorded for this resource yet.",
      formHeading: "Apply restriction",
      subjectLabel: "Subject",
      causeLabel: "Restriction cause",
      untilLabel: "Active until (UTC RFC3339)",
      reasonLabel: "Measure reason",
      reasonPlaceholder: "Enter restriction reason",
      applyBtn: "Apply restriction",
      applyingBtn: "Applying…",
      liftBtn: "Lift restriction",
      liftingBtn: "Lifting…",
      stateInForce: "In force (IN_FORCE)",
      stateLifted: "Lifted (LIFTED)",
      stateExpired: "Expired (EXPIRED)",
      expiresLabel: "Expires",
      operationLabel: "Operation",
    },
    effective: {
      heading: "Combined Effective Permissions",
      subtitle:
        "Combines all active causes (ONBOARDING, SPAM, ABUSE, MANUAL) and Telegram external readback without auto-raising rights on UNKNOWN.",
      subjectLabel: "Select subject",
      refreshBtn: "Recalculate rights",
      emptySubjects: "No subjects available for effective evaluation.",
      stateLabel: "Effective state",
      dimensionsHeading: "Permission dimensions",
      sendMessagesLabel: "Send messages",
      sendMediaLabel: "Send media",
      joinLabel: "Join",
      allowed: "Allowed",
      blocked: "Restricted",
      blockingCausesLabel: "Active blocking causes",
      liftedCausesLabel: "Lifted causes",
      expiredCausesLabel: "Expired causes",
      noneLabel: "None",
      deferredFlagLabel: "Rights elevation deferred (raise_rights_deferred)",
      deferredYes: "Yes — external readback is UNKNOWN; rights are not auto-raised",
      deferredNo: "No",
      externalReadbackLabel: "External Telegram readback",
      externalControlHeading: "Record external readback fact",
      externalStateLabel: "External readback state",
      externalReasonLabel: "Readback note",
      externalReasonPlaceholder: "For example: pre-existing Telegram restriction observed",
      externalSetBtn: "Save external fact",
      auditHeading: "Moderation Audit Log",
      auditEmpty: "No audit entries recorded yet.",
    },
    feedback: {
      signalRecorded: "Moderation signal recorded.",
      restrictionApplied: "Restriction applied and synchronization operation queued.",
      restrictionLifted:
        "Selected restriction lifted. Co-existing sanctions from other causes remain intact.",
      externalFactUpdated:
        "External readback fact saved; effective permissions recalculated.",
      effectiveRefreshed: "Effective permissions recalculated from server.",
    },
    errors: {
      offlineReadOnly:
        "Offline mode: recording signals, applying/lifting restrictions, and updating external facts are disabled.",
      invalidSignalEvidenceBasis:
        "Rejected by server: weak basis (name/script, language, silence, or missing row) cannot prove a bot or violation.",
      invalidTelegramBotFlag:
        "Rejected by server: telegram_is_bot flag is only allowed with TELEGRAM_BOT_FLAG and TELEGRAM_IS_BOT_TRUE.",
      basicGroupUnsupported:
        "Basic Telegram groups do not support per-member moderation restrictions (409).",
      versionConflict:
        "Version conflict (VERSION_CONFLICT). Reloaded the latest state from the server.",
      invalidState:
        "Action is not allowed for the current resource or restriction state (409).",
      forbiddenAction: "Your current role is not permitted to run this moderation action (403).",
      genericActionError: "Moderation action failed. Check inputs and permissions, then retry.",
    },
    announcements: {
      loadedPrefix: "Moderation workspace updated. Signals:",
      signalRecorded: "Moderation signal recorded.",
      restrictionApplied: "Restriction applied.",
      restrictionLifted: "Restriction lifted.",
      externalFactUpdated: "External fact updated.",
    },
  },
};

export function formatSignalKindLabel(kind: string, copy: ModerationCopy): string {
  switch (kind) {
    case "ALL":
      return copy.signalKinds.ALL;
    case "TELEGRAM_BOT_FLAG":
      return copy.signalKinds.TELEGRAM_BOT_FLAG;
    case "CONFIRMED_VIOLATION":
      return copy.signalKinds.CONFIRMED_VIOLATION;
    case "SUSPICION":
      return copy.signalKinds.SUSPICION;
    case "UNKNOWN_OBSERVATION":
      return copy.signalKinds.UNKNOWN_OBSERVATION;
    default:
      return kind;
  }
}

export function formatEffectiveStateLabel(state: string, copy: ModerationCopy): string {
  switch (state) {
    case "UNRESTRICTED":
      return copy.effectiveStates.UNRESTRICTED;
    case "RESTRICTED":
      return copy.effectiveStates.RESTRICTED;
    case "UNKNOWN_EXTERNAL":
      return copy.effectiveStates.UNKNOWN_EXTERNAL;
    default:
      return state;
  }
}

export function formatCauseLabel(cause: string, copy: ModerationCopy): string {
  switch (cause) {
    case "ONBOARDING":
      return copy.causes.ONBOARDING;
    case "SPAM":
      return copy.causes.SPAM;
    case "ABUSE":
      return copy.causes.ABUSE;
    case "MANUAL":
      return copy.causes.MANUAL;
    case "EXTERNAL_MANUAL_DENY":
      return copy.causes.EXTERNAL_MANUAL_DENY;
    default:
      return cause;
  }
}

export function formatReadbackStateLabel(state: string, copy: ModerationCopy): string {
  switch (state) {
    case "NONE":
      return copy.readbackStates.NONE;
    case "CONFIRMED":
      return copy.readbackStates.CONFIRMED;
    case "ABSENT":
      return copy.readbackStates.ABSENT;
    case "UNKNOWN":
      return copy.readbackStates.UNKNOWN;
    default:
      return state;
  }
}

export function formatEvidenceBasisLabel(basis: string, copy: ModerationCopy): string {
  switch (basis) {
    case "TELEGRAM_IS_BOT_TRUE":
      return copy.evidenceBases.TELEGRAM_IS_BOT_TRUE;
    case "CONFIRMED_SPAM_EVENT":
      return copy.evidenceBases.CONFIRMED_SPAM_EVENT;
    case "CONFIRMED_ABUSE_EVENT":
      return copy.evidenceBases.CONFIRMED_ABUSE_EVENT;
    case "HEURISTIC_PATTERN":
      return copy.evidenceBases.HEURISTIC_PATTERN;
    case "INCOMPLETE_EVENT_LOG":
      return copy.evidenceBases.INCOMPLETE_EVENT_LOG;
    case "NAME_SCRIPT_ONLY":
      return copy.evidenceBases.NAME_SCRIPT_ONLY;
    case "LANGUAGE_ONLY":
      return copy.evidenceBases.LANGUAGE_ONLY;
    case "SILENCE_ONLY":
      return copy.evidenceBases.SILENCE_ONLY;
    case "MISSING_MEMBERSHIP_ROW":
      return copy.evidenceBases.MISSING_MEMBERSHIP_ROW;
    default:
      return basis;
  }
}
