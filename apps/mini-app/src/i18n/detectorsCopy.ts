/**
 * DEV-35 S3 Bilingual (RU / EN) Detectors & Newcomer/Raid Protection Copy.
 *
 * Strictly zero Cyrillic characters in `DETECTORS_COPY.en`.
 * NOTE: Raw `prohibited_tokens` inside `anti_profanity_ru` / `anti_profanity_en`
 * are NEVER translated when switching UI locale.
 */
import type { Locale } from "./index";

export interface DetectorsCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly goModerationBtn: string;
  readonly goRulesBtn: string;
  readonly resourceLabel: string;
  readonly loadingMessage: string;
  readonly forbiddenTitle: string;
  readonly forbiddenBody: string;
  readonly nonClaimHeading: string;
  readonly nonClaimNotice: string;
  readonly readOnlyNotice: string;
  readonly states: {
    readonly MATCH: string;
    readonly NO_MATCH: string;
    readonly STOPPED: string;
    readonly INACTIVE: string;
    readonly ACTIVE: string;
    readonly EXPIRED: string;
    readonly OBSERVED_ONLY: string;
    readonly LIMITED: string;
  };
  readonly outcomes: {
    readonly FLOOD_BELOW_THRESHOLD: string;
    readonly FLOOD_THRESHOLD_EXCEEDED: string;
    readonly FLOOD_OVERFLOW_PAUSED: string;
    readonly EDIT_IGNORED: string;
    readonly UNKNOWN_HISTORY: string;
    readonly DUPLICATE_JOIN_DEDUP: string;
    readonly MODE_EXPIRED: string;
    readonly MODE_INACTIVE: string;
    readonly NEWCOMER_REVIEW_CREATED: string;
    readonly NEWCOMER_ALREADY_REVIEWED: string;
    readonly NEWCOMER_WINDOW_ELAPSED: string;
    readonly QUOTA_LIMITED: string;
  };
  readonly feedback: {
    readonly evaluationDonePrefix: string;
    readonly policyUpdated: string;
    readonly reviewDecidedPrefix: string;
    readonly floodObservedPrefix: string;
    readonly stepUpMinted: string;
    readonly protectionStartedPrefix: string;
    readonly protectionStopped: string;
    readonly joinObservedPrefix: string;
  };
  readonly errors: {
    readonly offlineReadOnly: string;
    readonly clockUnsafe: string;
    readonly alreadyActive: string;
    readonly stepUpRequired: string;
    readonly stepUpExpired: string;
    readonly stepUpConsumed: string;
    readonly versionConflict: string;
    readonly invalidDuration: string;
    readonly forbiddenAction: string;
    readonly noActiveModeToStop: string;
    readonly genericActionError: string;
  };
  readonly announcements: {
    readonly loadedPrefix: string;
    readonly evaluated: string;
    readonly floodObserved: string;
    readonly protectionUpdated: string;
  };
}

export const DETECTORS_COPY: Record<Locale, DetectorsCopy> = {
  ru: {
    title: "Детекторы и режим защиты от рейдов",
    subtitle:
      "Анти-спам, локализованный анти-мат (без перевода исходных токенов), скользящее окно анти-флуда (SHA-256 без хранения текста) и режим защиты новичков/от рейдов с Step-Up.",
    refreshBtn: "Обновить",
    goModerationBtn: "Модерация",
    goRulesBtn: "Правила",
    resourceLabel: "Пространство защиты",
    loadingMessage: "Загружаем политики детекторов, окна анти-флуда и режим защиты…",
    forbiddenTitle: "Доступ к разделу защиты запрещён",
    forbiddenBody:
      "У текущей роли нет права просмотра детекторов и режимов защиты в этом проекте.",
    nonClaimHeading: "Честные границы наблюдаемости",
    nonClaimNotice:
      "Детекторы и режим защиты опираются только на наблюдаемые события (OBSERVED_ONLY): неизвестная история никогда не классифицируется как новичок или бот, а срабатывания создают проверку REVIEW без скрытого авто-бана.",
    readOnlyNotice:
      "Режим ограниченного доступа: изменение политик и запуск/остановка режима защиты требуют административных прав.",
    states: {
      MATCH: "Сработало (MATCH)",
      NO_MATCH: "Не сработало (NO_MATCH)",
      STOPPED: "Остановлено (STOPPED)",
      INACTIVE: "Не активен (INACTIVE)",
      ACTIVE: "Активен (ACTIVE)",
      EXPIRED: "Истёк (EXPIRED)",
      OBSERVED_ONLY: "Только наблюдаемые (OBSERVED_ONLY)",
      LIMITED: "Ограничено квотой (LIMITED)",
    },
    outcomes: {
      FLOOD_BELOW_THRESHOLD: "Ниже порога флуда",
      FLOOD_THRESHOLD_EXCEEDED: "Порог флуда превышен",
      FLOOD_OVERFLOW_PAUSED: "Окно переполнено (пауза)",
      EDIT_IGNORED: "Редактирование проигнорировано",
      UNKNOWN_HISTORY: "История неизвестна (проверка не создана)",
      DUPLICATE_JOIN_DEDUP: "Дубликат входа (дедупликация)",
      MODE_EXPIRED: "Режим защиты истёк",
      MODE_INACTIVE: "Режим защиты не активен",
      NEWCOMER_REVIEW_CREATED: "Создана проверка новичка (REVIEW)",
      NEWCOMER_ALREADY_REVIEWED: "Новичок уже проверен в этом режиме",
      NEWCOMER_WINDOW_ELAPSED: "Окно новичка (24 ч) завершено",
      QUOTA_LIMITED: "Достигнут лимит фактов режима защиты",
    },
    feedback: {
      evaluationDonePrefix: "Проверка детектора завершена:",
      policyUpdated: "Политика детектора обновлена.",
      reviewDecidedPrefix: "Решение по элементу проверки сохранено:",
      floodObservedPrefix: "Событие анти-флуда обработано:",
      stepUpMinted: "Одноразовый Step-Up proof получен для управления режимом защиты.",
      protectionStartedPrefix: "Режим защиты активирован:",
      protectionStopped: "Режим защиты остановлен.",
      joinObservedPrefix: "Событие входа обработано:",
    },
    errors: {
      offlineReadOnly:
        "Автономный режим: оценки, наблюдения, обновление политик и управление режимом защиты отключены.",
      clockUnsafe:
        "Отклонено сервером (409 CLOCK_UNSAFE): метка времени меньше отсечки окна анти-флуда.",
      alreadyActive:
        "Режим защиты уже активен и не истёк (409 ALREADY_ACTIVE). Остановите текущий режим или дождитесь его истечения.",
      stepUpRequired:
        "Для запуска и остановки режима защиты требуется свежий одноразовый Step-Up proof.",
      stepUpExpired:
        "Срок действия Step-Up proof истёк. Получите новый proof и повторите.",
      stepUpConsumed:
        "Этот Step-Up proof уже использован. Получите новый одноразовый proof.",
      versionConflict:
        "Конфликт версий состояния детекторов (VERSION_CONFLICT). Загружены актуальные данные с сервера.",
      invalidDuration:
        "Длительность режима защиты должна быть в диапазоне от 60 до 3600 секунд.",
      forbiddenAction:
        "У текущей роли нет права выполнять это действие защиты (403).",
      noActiveModeToStop: "Нет активного режима защиты для остановки.",
      genericActionError:
        "Не удалось выполнить действие детекторов. Проверьте параметры и права.",
    },
    announcements: {
      loadedPrefix: "Экран защиты обновлён. Элементов проверки:",
      evaluated: "Проверка детектора завершена.",
      floodObserved: "Наблюдение анти-флуда выполнено.",
      protectionUpdated: "Состояние режима защиты обновлено.",
    },
  },
  en: {
    title: "Detectors & Raid Protection",
    subtitle:
      "Anti-spam, locale-bound anti-profanity (raw tokens never translated), SHA-256 sliding-window anti-flood, and Step-Up guarded newcomer/raid protection.",
    refreshBtn: "Refresh",
    goModerationBtn: "Moderation",
    goRulesBtn: "Rules",
    resourceLabel: "Protection space",
    loadingMessage: "Loading detector policies, anti-flood windows, and protection mode…",
    forbiddenTitle: "Access to protection workspace denied",
    forbiddenBody:
      "Your current role does not hold permission to view detectors or protection modes in this project.",
    nonClaimHeading: "Honest Observability Boundaries",
    nonClaimNotice:
      "Detectors and protection modes rely strictly on observed events (OBSERVED_ONLY): unknown history is never classified as a newcomer or bot, and matches emit REVIEW items without hidden auto-bans.",
    readOnlyNotice:
      "Restricted access mode: updating policies and starting or stopping protection mode require administrative permissions.",
    states: {
      MATCH: "Matched (MATCH)",
      NO_MATCH: "No match (NO_MATCH)",
      STOPPED: "Stopped (STOPPED)",
      INACTIVE: "Inactive (INACTIVE)",
      ACTIVE: "Active (ACTIVE)",
      EXPIRED: "Expired (EXPIRED)",
      OBSERVED_ONLY: "Observed only (OBSERVED_ONLY)",
      LIMITED: "Quota limited (LIMITED)",
    },
    outcomes: {
      FLOOD_BELOW_THRESHOLD: "Below flood threshold",
      FLOOD_THRESHOLD_EXCEEDED: "Flood threshold exceeded",
      FLOOD_OVERFLOW_PAUSED: "Window overflow paused",
      EDIT_IGNORED: "Message edit ignored",
      UNKNOWN_HISTORY: "History unknown (no review created)",
      DUPLICATE_JOIN_DEDUP: "Duplicate join deduplicated",
      MODE_EXPIRED: "Protection mode expired",
      MODE_INACTIVE: "Protection mode inactive",
      NEWCOMER_REVIEW_CREATED: "Newcomer review created (REVIEW)",
      NEWCOMER_ALREADY_REVIEWED: "Newcomer already reviewed in this mode",
      NEWCOMER_WINDOW_ELAPSED: "24h newcomer window elapsed",
      QUOTA_LIMITED: "Protection fact quota reached",
    },
    feedback: {
      evaluationDonePrefix: "Detector evaluation finished:",
      policyUpdated: "Detector policy updated.",
      reviewDecidedPrefix: "Review decision recorded:",
      floodObservedPrefix: "Anti-flood observation processed:",
      stepUpMinted: "Single-use Step-Up proof minted for protection mode control.",
      protectionStartedPrefix: "Protection mode activated:",
      protectionStopped: "Protection mode stopped.",
      joinObservedPrefix: "Join observation processed:",
    },
    errors: {
      offlineReadOnly:
        "Offline mode: evaluations, observations, policy updates, and protection controls are disabled.",
      clockUnsafe:
        "Rejected by server (409 CLOCK_UNSAFE): timestamp precedes the anti-flood window watermark.",
      alreadyActive:
        "Protection mode is already active and unexpired (409 ALREADY_ACTIVE). Stop it or wait until expiration.",
      stepUpRequired:
        "A fresh single-use Step-Up proof is required to start or stop protection mode.",
      stepUpExpired:
        "The Step-Up proof has expired. Mint a fresh proof and retry.",
      stepUpConsumed:
        "This Step-Up proof has already been consumed. Mint a new single-use proof.",
      versionConflict:
        "Detector state version conflict (VERSION_CONFLICT). Reloaded the latest server state.",
      invalidDuration:
        "Protection mode duration must be between 60 and 3600 seconds.",
      forbiddenAction:
        "Your current role is not permitted to perform this protection action (403).",
      noActiveModeToStop: "There is no active protection mode to stop.",
      genericActionError:
        "Detector action failed. Check inputs and permissions, then retry.",
    },
    announcements: {
      loadedPrefix: "Protection workspace refreshed. Review items:",
      evaluated: "Detector evaluation completed.",
      floodObserved: "Anti-flood observation completed.",
      protectionUpdated: "Protection mode state updated.",
    },
  },
};

export function formatDetectorStateLabel(
  state: string,
  copy: DetectorsCopy,
): string {
  const dict = copy.states as Record<string, string>;
  return Object.prototype.hasOwnProperty.call(dict, state) ? dict[state] : state;
}

export function formatDetectorOutcomeLabel(
  outcome: string,
  copy: DetectorsCopy,
): string {
  const dict = copy.outcomes as Record<string, string>;
  return Object.prototype.hasOwnProperty.call(dict, outcome) ? dict[outcome] : outcome;
}
