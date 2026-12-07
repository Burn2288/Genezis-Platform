/**
 * DEV-31 S3 Bilingual (RU / EN) Spaces, Interests, Starter Policy & Grants Copy.
 *
 * Strictly zero untranslated keys, zero mixed-language leakage, and honest
 * separation between local AccessGrant state and Telegram observation.
 */
import type { Locale } from "./index";

export interface SpacesCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly goOnboardingBtn: string;
  readonly goQueueBtn: string;
  readonly loadingMessage: string;
  readonly forbiddenTitle: string;
  readonly forbiddenBody: string;
  readonly sanctionBannerTitle: string;
  readonly sanctionBannerBody: string;
  readonly pinnedStarterTitle: string;
  readonly pinnedStarterRevisionPrefix: string;
  readonly pinnedStarterSpacesLabel: string;
  readonly filters: {
    readonly sectionTitle: string;
    readonly kindLabel: string;
    readonly searchLabel: string;
    readonly searchPlaceholder: string;
    readonly resetBtn: string;
    readonly kinds: {
      readonly ALL: string;
      readonly APP_SECTION: string;
      readonly PRIVATE_CHAT: string;
      readonly CHANNEL: string;
      readonly FORUM_TOPIC: string;
    };
  };
  readonly interests: {
    readonly sectionTitle: string;
    readonly subtitle: string;
    readonly emptyTags: string;
    readonly saveBtn: string;
    readonly savingBtn: string;
    readonly savedBanner: string;
    readonly versionLabel: string;
    readonly selectedCountLabel: string;
    readonly tagLabels: {
      readonly general: string;
      readonly onboarding: string;
      readonly news: string;
      readonly announcements: string;
      readonly analytics: string;
      readonly vip: string;
      readonly advisory: string;
      readonly engineering: string;
      readonly product: string;
      readonly community: string;
      readonly moderation: string;
      readonly support: string;
    };
  };
  readonly catalog: {
    readonly sectionTitle: string;
    readonly emptyTitle: string;
    readonly emptyFilteredBody: string;
    readonly emptyAllBody: string;
    readonly aclScopeLabel: string;
    readonly starterBadge: string;
    readonly recommendedBadge: string;
    readonly grantStateLabel: string;
    readonly observationLabel: string;
    readonly localNotPresentHint: string;
    readonly pendingRequestBadge: string;
    readonly requestBtn: string;
    readonly requestingBtn: string;
    readonly requestCreatedBanner: string;
    readonly openQueueLink: string;
    readonly openOnboardingLink: string;
    readonly topicNavTitle: string;
    readonly topicNavNotice: string;
    readonly topicParentLabel: string;
    readonly topicThreadLabel: string;
    readonly topicLinkLabel: string;
    readonly grantStates: {
      readonly NONE: string;
      readonly PENDING: string;
      readonly GRANTED: string;
      readonly EXPIRED: string;
      readonly REVOKED: string;
    };
    readonly observationStates: {
      readonly PRESENT: string;
      readonly ABSENT: string;
      readonly UNKNOWN: string;
    };
    readonly aclScopes: {
      readonly APP_ACL: string;
      readonly TELEGRAM_PRIVATE: string;
      readonly TELEGRAM_CHANNEL: string;
      readonly NAVIGATION_ONLY: string;
    };
  };
  readonly policyFeedback: {
    readonly published: string;
    readonly stepUpRequired: string;
    readonly stepUpExpired: string;
    readonly forumTopicBlocked: string;
    readonly versionConflict: string;
  };
  readonly grantFeedback: {
    readonly granted: string;
    readonly revoked: string;
    readonly expired: string;
    readonly sanctionOrStateBlocked: string;
    readonly versionConflict: string;
  };
  readonly errors: {
    readonly offlineReadOnly: string;
    readonly genericActionError: string;
    readonly requestAlreadyPending: string;
    readonly resourceNotFound: string;
  };
  readonly announcements: {
    readonly loadedPrefix: string;
    readonly interestsSaved: string;
    readonly requestCreated: string;
    readonly policyPublished: string;
    readonly grantUpdated: string;
  };
}

export const SPACES_COPY: Record<Locale, SpacesCopy> = {
  ru: {
    title: "Пространства и доступ",
    subtitle:
      "Каталог разделов приложения, приватных чатов, каналов и навигации по топикам форума. Локальный грант доступа отображается отдельно от наблюдения Telegram.",
    refreshBtn: "Обновить",
    goOnboardingBtn: "Статус анкеты",
    goQueueBtn: "Очередь решений",
    loadingMessage: "Загружаем каталог пространств и политики доступа…",
    forbiddenTitle: "Доступ к каталогу пространств запрещён",
    forbiddenBody:
      "У текущей роли нет права просмотра пространств в этом проекте.",
    sanctionBannerTitle: "Действует активное ограничение модерации",
    sanctionBannerBody:
      "Запрос дополнительных пространств и выдача новых грантов заблокированы до снятия ограничения. Политика пространств и гранты не снимают санкции.",
    pinnedStarterTitle: "Зафиксированный стартовый пакет при вступлении",
    pinnedStarterRevisionPrefix: "Ревизия политики",
    pinnedStarterSpacesLabel: "Выданные стартовые пространства",
    filters: {
      sectionTitle: "Фильтр каталога",
      kindLabel: "Тип пространства",
      searchLabel: "Поиск по названию, описанию или тегу",
      searchPlaceholder: "Например: аналитика, новости, форум…",
      resetBtn: "Сбросить фильтры",
      kinds: {
        ALL: "Все типы",
        APP_SECTION: "Раздел приложения",
        PRIVATE_CHAT: "Приватный чат",
        CHANNEL: "Канал",
        FORUM_TOPIC: "Топик форума (навигация)",
      },
    },
    interests: {
      sectionTitle: "Мои интересы",
      subtitle:
        "Выберите темы, чтобы подсветить рекомендованные пространства и навигационные топики.",
      emptyTags: "Теги интересов для этого сообщества пока не заданы.",
      saveBtn: "Сохранить интересы",
      savingBtn: "Сохраняем…",
      savedBanner: "Интересы сохранены. Рекомендации в каталоге обновлены.",
      versionLabel: "Версия профиля интересов",
      selectedCountLabel: "Выбрано тегов",
      tagLabels: {
        general: "Общее",
        onboarding: "Вступление",
        news: "Новости",
        announcements: "Объявления",
        analytics: "Аналитика",
        vip: "VIP",
        advisory: "Советники",
        engineering: "Разработка",
        product: "Продукт",
        community: "Сообщество",
        moderation: "Модерация",
        support: "Поддержка",
      },
    },
    catalog: {
      sectionTitle: "Каталог пространств",
      emptyTitle: "Пространства не найдены",
      emptyFilteredBody:
        "По выбранному типу или поисковому запросу нет подходящих пространств.",
      emptyAllBody: "В этом сообществе пока нет опубликованных пространств.",
      aclScopeLabel: "Область ACL",
      starterBadge: "Стартовый пакет",
      recommendedBadge: "Рекомендовано по интересам",
      grantStateLabel: "Локальный грант",
      observationLabel: "Наблюдение Telegram",
      localNotPresentHint:
        "Локальный грант «Выдан» не означает подтверждённое присутствие в Telegram — наблюдение отслеживается отдельно.",
      pendingRequestBadge: "Заявка на проверке",
      requestBtn: "Запросить доступ",
      requestingBtn: "Отправляем заявку…",
      requestCreatedBanner:
        "Заявка на дополнительное пространство создана и отправлена в очередь решений.",
      openQueueLink: "Перейти в очередь решений",
      openOnboardingLink: "Открыть статус анкеты",
      topicNavTitle: "Навигация по топику форума",
      topicNavNotice:
        "Только навигация: топик форума не предоставляет отдельный приватный ACL на чтение и не выдаётся как грант.",
      topicParentLabel: "Родительская группа",
      topicThreadLabel: "ID ветки топика",
      topicLinkLabel: "Навигационная ссылка",
      grantStates: {
        NONE: "Нет гранта",
        PENDING: "Ожидает решения",
        GRANTED: "Выдан",
        EXPIRED: "Истёк",
        REVOKED: "Отозван",
      },
      observationStates: {
        PRESENT: "Присутствует в Telegram",
        ABSENT: "Отсутствует в Telegram",
        UNKNOWN: "Наблюдение неизвестно",
      },
      aclScopes: {
        APP_ACL: "Доступ внутри приложения",
        TELEGRAM_PRIVATE: "Приватный доступ Telegram",
        TELEGRAM_CHANNEL: "Канал Telegram",
        NAVIGATION_ONLY: "Только навигация (без приватного ACL)",
      },
    },
    policyFeedback: {
      published:
        "Новая ревизия стартовой политики опубликована. Ранее выданные гранты и закрепления прошлых участников не изменены.",
      stepUpRequired:
        "Для публикации стартовой политики требуется свежий одноразовый Step-Up proof.",
      stepUpExpired:
        "Срок действия Step-Up proof истёк. Получите свежее подтверждение и повторите публикацию.",
      forumTopicBlocked:
        "Топик форума (навигация) нельзя включить в стартовую политику или выдать как грант (409).",
      versionConflict:
        "Конфликт версий стартовой политики (VERSION_CONFLICT). Загружена актуальная ревизия — проверьте её и повторите.",
    },
    grantFeedback: {
      granted:
        "Грант доступа выдан и поставлен в очередь синхронизации. Наблюдение Telegram обновляется отдельно.",
      revoked: "Грант доступа отозван; создана операция синхронизации.",
      expired: "Грант доступа переведён в статус «Истёк»; создана операция синхронизации.",
      sanctionOrStateBlocked:
        "Операция отклонена сервером (409 INVALID_STATE): проверьте активные санкции модерации, дубликат гранта или тип ресурса (топик форума не выдаётся).",
      versionConflict:
        "Конфликт версий гранта (VERSION_CONFLICT). Список грантов обновлён актуальными данными с сервера.",
    },
    errors: {
      offlineReadOnly:
        "Автономный режим: изменения политик, интересов, заявок и грантов отключены до восстановления сети.",
      genericActionError: "Не удалось выполнить операцию. Проверьте права и повторите попытку.",
      requestAlreadyPending: "Заявка на это пространство уже находится в очереди на рассмотрении.",
      resourceNotFound:
        "Выбранное пространство не найдено в текущем проекте или недоступно для запроса.",
    },
    announcements: {
      loadedPrefix: "Каталог пространств обновлён. Доступно пространств:",
      interestsSaved: "Интересы сохранены.",
      requestCreated: "Заявка на дополнительное пространство отправлена.",
      policyPublished: "Новая ревизия стартовой политики опубликована.",
      grantUpdated: "Состояние гранта доступа обновлено.",
    },
  },
  en: {
    title: "Spaces & Access",
    subtitle:
      "Browse app sections, private chats, channels, and forum topic navigation. Local access grants are tracked separately from Telegram observation.",
    refreshBtn: "Refresh",
    goOnboardingBtn: "Onboarding status",
    goQueueBtn: "Decision queue",
    loadingMessage: "Loading spaces catalog and access policies…",
    forbiddenTitle: "Access to spaces catalog denied",
    forbiddenBody:
      "Your current role does not hold permission to view spaces in this project.",
    sanctionBannerTitle: "Active moderation sanction in force",
    sanctionBannerBody:
      "Requesting additional spaces and issuing new access grants are blocked until the sanction is lifted. Space policies and grants never lift sanctions.",
    pinnedStarterTitle: "Pinned starter package at admission",
    pinnedStarterRevisionPrefix: "Policy revision",
    pinnedStarterSpacesLabel: "Granted starter spaces",
    filters: {
      sectionTitle: "Catalog filters",
      kindLabel: "Space kind",
      searchLabel: "Search by name, description, or tag",
      searchPlaceholder: "For example: analytics, news, forum…",
      resetBtn: "Reset filters",
      kinds: {
        ALL: "All kinds",
        APP_SECTION: "App section",
        PRIVATE_CHAT: "Private chat",
        CHANNEL: "Channel",
        FORUM_TOPIC: "Forum topic (navigation)",
      },
    },
    interests: {
      sectionTitle: "My interests",
      subtitle:
        "Select interest tags to highlight recommended spaces and forum navigation topics.",
      emptyTags: "No interest tags are configured for this community yet.",
      saveBtn: "Save interests",
      savingBtn: "Saving…",
      savedBanner: "Interests saved. Catalog recommendations updated.",
      versionLabel: "Interest profile version",
      selectedCountLabel: "Selected tags",
      tagLabels: {
        general: "General",
        onboarding: "Onboarding",
        news: "News",
        announcements: "Announcements",
        analytics: "Analytics",
        vip: "VIP",
        advisory: "Advisory",
        engineering: "Engineering",
        product: "Product",
        community: "Community",
        moderation: "Moderation",
        support: "Support",
      },
    },
    catalog: {
      sectionTitle: "Spaces catalog",
      emptyTitle: "No spaces found",
      emptyFilteredBody:
        "No spaces match the selected kind or search query.",
      emptyAllBody: "No spaces are published in this community yet.",
      aclScopeLabel: "ACL scope",
      starterBadge: "Starter package",
      recommendedBadge: "Recommended by interests",
      grantStateLabel: "Local grant",
      observationLabel: "Telegram observation",
      localNotPresentHint:
        "A local Granted state does not imply confirmed Telegram presence — observation is tracked independently.",
      pendingRequestBadge: "Request pending",
      requestBtn: "Request access",
      requestingBtn: "Submitting request…",
      requestCreatedBanner:
        "Additional space access request submitted to the decision queue.",
      openQueueLink: "Open decision queue",
      openOnboardingLink: "Open onboarding status",
      topicNavTitle: "Forum topic navigation",
      topicNavNotice:
        "Navigation only: a forum topic never grants separate private reading ACL and cannot be issued as an access grant.",
      topicParentLabel: "Parent group",
      topicThreadLabel: "Topic thread ID",
      topicLinkLabel: "Navigation link",
      grantStates: {
        NONE: "No grant",
        PENDING: "Pending review",
        GRANTED: "Granted",
        EXPIRED: "Expired",
        REVOKED: "Revoked",
      },
      observationStates: {
        PRESENT: "Present in Telegram",
        ABSENT: "Absent in Telegram",
        UNKNOWN: "Observation unknown",
      },
      aclScopes: {
        APP_ACL: "In-app access control",
        TELEGRAM_PRIVATE: "Telegram private access",
        TELEGRAM_CHANNEL: "Telegram channel",
        NAVIGATION_ONLY: "Navigation only (no private ACL)",
      },
    },
    policyFeedback: {
      published:
        "New starter policy revision published. Prior entrants' pinned admissions and existing grants remain untouched.",
      stepUpRequired:
        "Publishing a starter policy requires a fresh single-use Step-Up proof.",
      stepUpExpired:
        "The Step-Up proof has expired. Obtain a fresh verification proof and retry.",
      forumTopicBlocked:
        "Forum topics are navigation-only and cannot be added to the starter policy or granted (409).",
      versionConflict:
        "Starter policy version conflict (VERSION_CONFLICT). Reloaded the latest revision — review it before retrying.",
    },
    grantFeedback: {
      granted:
        "Access grant issued and synchronization queued. Telegram observation is tracked separately.",
      revoked: "Access grant revoked; linked synchronization operation queued.",
      expired: "Access grant marked expired; linked synchronization operation queued.",
      sanctionOrStateBlocked:
        "Action rejected by server (409 INVALID_STATE): check active moderation sanctions, duplicate active grant, or non-grantable ForumTopic resource.",
      versionConflict:
        "Grant version conflict (VERSION_CONFLICT). Reloaded the latest grant list from the server.",
    },
    errors: {
      offlineReadOnly:
        "Offline mode: policy publishing, interest updates, access requests, and grant actions are disabled until connectivity returns.",
      genericActionError: "Action failed. Check permissions and try again.",
      requestAlreadyPending: "An access request for this space is already pending review.",
      resourceNotFound:
        "The selected space was not found in this project or is not available for requests.",
    },
    announcements: {
      loadedPrefix: "Spaces catalog refreshed. Spaces shown:",
      interestsSaved: "Interests saved.",
      requestCreated: "Additional space request submitted.",
      policyPublished: "New starter policy revision published.",
      grantUpdated: "Access grant state updated.",
    },
  },
};

export function formatSpaceKindLabel(kind: string, copy: SpacesCopy): string {
  switch (kind) {
    case "APP_SECTION":
      return copy.filters.kinds.APP_SECTION;
    case "PRIVATE_CHAT":
      return copy.filters.kinds.PRIVATE_CHAT;
    case "CHANNEL":
      return copy.filters.kinds.CHANNEL;
    case "FORUM_TOPIC":
      return copy.filters.kinds.FORUM_TOPIC;
    default:
      return kind;
  }
}

export function formatAclScopeLabel(aclScope: string, copy: SpacesCopy): string {
  switch (aclScope.toUpperCase()) {
    case "APP_ACL":
      return copy.catalog.aclScopes.APP_ACL;
    case "TELEGRAM_PRIVATE":
      return copy.catalog.aclScopes.TELEGRAM_PRIVATE;
    case "TELEGRAM_CHANNEL":
      return copy.catalog.aclScopes.TELEGRAM_CHANNEL;
    case "NAVIGATION_ONLY":
      return copy.catalog.aclScopes.NAVIGATION_ONLY;
    default:
      return aclScope;
  }
}

export function formatInterestTagLabel(tag: string, copy: SpacesCopy): string {
  const key = tag.trim().toLowerCase();
  const dict = copy.interests.tagLabels as Record<string, string>;
  if (Object.prototype.hasOwnProperty.call(dict, key)) {
    return dict[key];
  }
  return tag;
}
