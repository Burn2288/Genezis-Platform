/**
 * DEV-32 S3 Bilingual (RU / EN) Existing Member Migration Copy (`migrationCopy.ts`).
 *
 * Strictly zero untranslated keys, zero Cyrillic characters in EN, and honest
 * coverage/UNKNOWN/enforcement messaging.
 */
import type { Locale } from "./index";

export interface MigrationCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly goEntryControlBtn: string;
  readonly goSpacesBtn: string;
  readonly loadingMessage: string;
  readonly forbiddenTitle: string;
  readonly forbiddenBody: string;
  readonly readOnlyNotice: string;
  readonly coverage: {
    readonly heading: string;
    readonly honestyNote: string;
    readonly totalCandidatesLabel: string;
    readonly verifiedLabel: string;
    readonly excludedLabel: string;
    readonly unverifiedLabel: string;
    readonly stateLabel: string;
    readonly states: {
      readonly PARTIAL: string;
      readonly UNKNOWN: string;
    };
  };
  readonly plans: {
    readonly heading: string;
    readonly emptyTitle: string;
    readonly emptyBody: string;
    readonly versionPrefix: string;
    readonly states: {
      readonly DRAFT: string;
      readonly RUNNING: string;
      readonly PAUSED: string;
      readonly COMPLETED: string;
      readonly CANCELLED: string;
      readonly EXPIRED: string;
    };
    readonly phases: {
      readonly NOTICE: string;
      readonly GRACE: string;
      readonly ENFORCING: string;
      readonly CLEANUP: string;
      readonly NONE: string;
    };
  };
  readonly resources: {
    readonly primarySupergroup: string;
    readonly basicGroup: string;
    readonly broadcastChannel: string;
    readonly discussionGroup: string;
    readonly betaPrimaryGroup: string;
    readonly fallbackPrefix: string;
  };
  readonly feedback: {
    readonly previewReady: string;
    readonly planCommitted: string;
    readonly activated: string;
    readonly paused: string;
    readonly resumed: string;
    readonly enforcementAuthorized: string;
    readonly finished: string;
    readonly cancelled: string;
    readonly stepExecutedPrefix: string;
  };
  readonly errors: {
    readonly offlineReadOnly: string;
    readonly stepUpRequired: string;
    readonly stepUpExpired: string;
    readonly stepUpAlreadyConsumed: string;
    readonly previewRequired: string;
    readonly previewExpired: string;
    readonly previewMismatch: string;
    readonly enforcementNotAuthorized: string;
    readonly graceNotElapsed: string;
    readonly versionConflict: string;
    readonly invalidState: string;
    readonly genericActionError: string;
  };
  readonly announcements: {
    readonly loadedPrefix: string;
    readonly previewCreated: string;
    readonly planCommitted: string;
    readonly lifecycleUpdated: string;
    readonly stepExecuted: string;
  };
}

export const MIGRATION_COPY: Record<Locale, MigrationCopy> = {
  ru: {
    title: "Миграция действующих участников",
    subtitle:
      "Планирование когорты по подтверждённым наблюдениям, поэтапный запуск с Step-Up подтверждением и честным сохранением статуса UNKNOWN.",
    refreshBtn: "Обновить",
    goEntryControlBtn: "Контроль входа",
    goSpacesBtn: "Пространства",
    loadingMessage: "Загружаем данные миграции, кандидатов и активные планы…",
    forbiddenTitle: "Доступ к разделу миграции запрещён",
    forbiddenBody:
      "У текущей роли нет права просмотра планов миграции в этом проекте.",
    readOnlyNotice:
      "Режим только для чтения: вы можете просматривать покрытие, планы и когорту, но запуск и изменение миграций требуют права управления.",
    coverage: {
      heading: "Покрытие наблюдаемой когорты",
      honestyNote:
        "Миграция охватывает только подтверждённое подмножество участников (OBSERVED_SUBSET). Непроверенные и исключённые кандидаты не попадают в когорту исполнения.",
      totalCandidatesLabel: "Всего кандидатов",
      verifiedLabel: "Подтверждены к миграции",
      excludedLabel: "Исключены / освобождены",
      unverifiedLabel: "Непроверенные (UNKNOWN)",
      stateLabel: "Состояние покрытия",
      states: {
        PARTIAL: "Частичное (PARTIAL)",
        UNKNOWN: "Неизвестно (UNKNOWN)",
      },
    },
    plans: {
      heading: "Планы миграции",
      emptyTitle: "Планов миграции пока нет",
      emptyBody:
        "Сначала выполните предпросмотр (Preview) и зафиксируйте план (Commit) с Step-Up подтверждением.",
      versionPrefix: "версия",
      states: {
        DRAFT: "Черновик",
        RUNNING: "Выполняется",
        PAUSED: "На паузе",
        COMPLETED: "Завершён",
        CANCELLED: "Отменён",
        EXPIRED: "Истёк",
      },
      phases: {
        NOTICE: "Уведомление",
        GRACE: "Льготный период",
        ENFORCING: "Принуждение",
        CLEANUP: "Завершение",
        NONE: "Не запущен",
      },
    },
    resources: {
      primarySupergroup: "Основная супергруппа Alpha",
      basicGroup: "Базовая группа Alpha",
      broadcastChannel: "Канал объявлений Alpha",
      discussionGroup: "Чат обсуждений Alpha",
      betaPrimaryGroup: "Основная группа Beta",
      fallbackPrefix: "Ресурс",
    },
    feedback: {
      previewReady:
        "Предпросмотр сформирован. Проверьте классификацию кандидатов и зафиксируйте план с Step-Up подтверждением.",
      planCommitted:
        "План миграции создан в статусе «Черновик». Непроверенные и исключённые кандидаты не включены в когорту.",
      activated: "План миграции активирован и переведён в выполнение.",
      paused: "План миграции поставлен на паузу. Курсор сохранён.",
      resumed: "Выполнение плана миграции возобновлено с сохранённого курсора.",
      enforcementAuthorized:
        "Фаза принуждения явно авторизована отдельным Step-Up подтверждением.",
      finished:
        "План миграции завершён. Все операции со статусом UNKNOWN сохранены без подмены.",
      cancelled: "План миграции отменён.",
      stepExecutedPrefix: "Шаг батча выполнен; обработано записей когорты:",
    },
    errors: {
      offlineReadOnly:
        "Автономный режим: планирование, переходы жизненного цикла и шаги выполнения отключены до восстановления сети.",
      stepUpRequired:
        "Для этого действия требуется свежий одноразовый Step-Up proof.",
      stepUpExpired:
        "Срок действия Step-Up proof истёк. Получите свежее подтверждение и повторите попытку.",
      stepUpAlreadyConsumed:
        "Этот Step-Up proof уже был использован. Получите новый одноразовый proof.",
      previewRequired:
        "Требуется актуальный токен предпросмотра (Preview). Обновите предпросмотр и повторите.",
      previewExpired:
        "Срок действия предпросмотра истёк. Сформируйте новый предпросмотр перед фиксацией.",
      previewMismatch:
        "Параметры или состав кандидатов изменились после предпросмотра. Выполните новый Preview.",
      enforcementNotAuthorized:
        "Принудительная фаза не авторизована. Сначала выполните явную авторизацию принуждения.",
      graceNotElapsed:
        "Льготный период ещё не завершён; дождитесь истечения окна перед этим переходом.",
      versionConflict:
        "Конфликт версий (VERSION_CONFLICT). Загружено актуальное состояние плана с сервера.",
      invalidState:
        "Действие недопустимо в текущем состоянии плана миграции или при нулевой подтверждённой когорте.",
      genericActionError:
        "Не удалось выполнить действие миграции. Проверьте параметры и права доступа.",
    },
    announcements: {
      loadedPrefix: "Экран миграции обновлён. Планов:",
      previewCreated: "Предпросмотр миграции готов.",
      planCommitted: "План миграции создан.",
      lifecycleUpdated: "Состояние плана миграции обновлено.",
      stepExecuted: "Шаг батча миграции выполнен.",
    },
  },
  en: {
    title: "Existing Member Migration",
    subtitle:
      "Plan observed-subset cohorts, run Step-Up guarded lifecycle transitions, and preserve UNKNOWN operation outcomes honestly.",
    refreshBtn: "Refresh",
    goEntryControlBtn: "Entry Control",
    goSpacesBtn: "Spaces",
    loadingMessage: "Loading migration candidates, coverage, and plans…",
    forbiddenTitle: "Access to migration workspace denied",
    forbiddenBody:
      "Your current role does not hold permission to view migration plans in this project.",
    readOnlyNotice:
      "Read-only mode: you can inspect coverage, plans, and cohort items, while planning and lifecycle transitions require management permission.",
    coverage: {
      heading: "Observed Cohort Coverage",
      honestyNote:
        "Migration operates strictly on the observed subset (OBSERVED_SUBSET). Unverified and exempt candidates never enter execution cohorts.",
      totalCandidatesLabel: "Total candidates",
      verifiedLabel: "Verified eligible",
      excludedLabel: "Excluded / exempt",
      unverifiedLabel: "Unverified (UNKNOWN)",
      stateLabel: "Coverage state",
      states: {
        PARTIAL: "Partial (PARTIAL)",
        UNKNOWN: "Unknown (UNKNOWN)",
      },
    },
    plans: {
      heading: "Migration Plans",
      emptyTitle: "No migration plans yet",
      emptyBody:
        "Run a Preview first and Commit a plan with a fresh Step-Up proof.",
      versionPrefix: "version",
      states: {
        DRAFT: "Draft",
        RUNNING: "Running",
        PAUSED: "Paused",
        COMPLETED: "Completed",
        CANCELLED: "Cancelled",
        EXPIRED: "Expired",
      },
      phases: {
        NOTICE: "Notice",
        GRACE: "Grace period",
        ENFORCING: "Enforcing",
        CLEANUP: "Cleanup",
        NONE: "Not started",
      },
    },
    resources: {
      primarySupergroup: "Alpha Primary Supergroup",
      basicGroup: "Alpha Basic Group",
      broadcastChannel: "Alpha Broadcast Channel",
      discussionGroup: "Alpha Discussion Group",
      betaPrimaryGroup: "Beta Primary Group",
      fallbackPrefix: "Resource",
    },
    feedback: {
      previewReady:
        "Preview computed. Review candidate eligibility counts and commit with a fresh Step-Up proof.",
      planCommitted:
        "Migration plan committed in Draft state. Unverified and exempt candidates were excluded from the cohort.",
      activated: "Migration plan activated and transitioned to Running.",
      paused: "Migration plan paused. Committed cursor preserved.",
      resumed: "Migration plan resumed from the last committed cursor.",
      enforcementAuthorized:
        "Enforcement phase explicitly authorized via dedicated Step-Up confirmation.",
      finished:
        "Migration plan completed. Individual UNKNOWN operations remain preserved unmasked.",
      cancelled: "Migration plan cancelled.",
      stepExecutedPrefix: "Batch step executed; cohort items processed:",
    },
    errors: {
      offlineReadOnly:
        "Offline mode: planning, lifecycle transitions, and batch steps are disabled until connectivity returns.",
      stepUpRequired:
        "A fresh single-use Step-Up proof is required for this action.",
      stepUpExpired:
        "The Step-Up proof has expired. Obtain a fresh verification proof and retry.",
      stepUpAlreadyConsumed:
        "This Step-Up proof has already been consumed. Obtain a new single-use proof.",
      previewRequired:
        "A fresh Preview token is required. Run Preview again and retry.",
      previewExpired:
        "The preview token has expired. Generate a fresh preview before committing.",
      previewMismatch:
        "Parameters or candidate eligibility changed since preview. Run a fresh Preview.",
      enforcementNotAuthorized:
        "Enforcement is not authorized yet. Authorize enforcement explicitly first.",
      graceNotElapsed:
        "The grace period has not elapsed yet; wait before executing this transition.",
      versionConflict:
        "Version conflict (VERSION_CONFLICT). Reloaded the latest server plan state.",
      invalidState:
        "Action is not allowed in the current plan state or when eligible cohort count is zero.",
      genericActionError:
        "Migration action failed. Check inputs and permissions, then retry.",
    },
    announcements: {
      loadedPrefix: "Migration workspace updated. Plans:",
      previewCreated: "Migration preview ready.",
      planCommitted: "Migration plan committed.",
      lifecycleUpdated: "Migration plan state updated.",
      stepExecuted: "Migration batch step executed.",
    },
  },
};

export function formatMigrationResourceName(
  resourceId: string,
  copy: MigrationCopy,
): string {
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
      return `${copy.resources.fallbackPrefix} (${resourceId})`;
  }
}

export function formatMigrationPlanStateLabel(
  state: string,
  copy: MigrationCopy,
): string {
  switch (state) {
    case "DRAFT":
      return copy.plans.states.DRAFT;
    case "RUNNING":
      return copy.plans.states.RUNNING;
    case "PAUSED":
      return copy.plans.states.PAUSED;
    case "COMPLETED":
      return copy.plans.states.COMPLETED;
    case "CANCELLED":
      return copy.plans.states.CANCELLED;
    case "EXPIRED":
      return copy.plans.states.EXPIRED;
    default:
      return state;
  }
}

export function formatMigrationPhaseLabel(
  phase: string | null | undefined,
  copy: MigrationCopy,
): string {
  if (!phase) {
    return copy.plans.phases.NONE;
  }
  switch (phase) {
    case "NOTICE":
      return copy.plans.phases.NOTICE;
    case "GRACE":
      return copy.plans.phases.GRACE;
    case "ENFORCING":
      return copy.plans.phases.ENFORCING;
    case "CLEANUP":
      return copy.plans.phases.CLEANUP;
    default:
      return phase;
  }
}
