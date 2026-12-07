import type { Translations } from "./index";

export const ru: Translations = {
  locale: "ru",
  localeCodeLabel: "RU",
  app: {
    brand: "GENEZIS",
    tagline: "Управление Telegram-сообществами",
    skipToContent: "Перейти к основному содержимому",
    nav: {
      home: "Главная",
      settings: "Настройки",
      back: "Назад",
      reentry: "Повторная проверка",
      logout: "Выйти",
    },
    syntheticBadge: "СИНТЕТИЧЕСКИЙ ТЕСТОВЫЙ АДАПТЕР",
    telegramNativeBadge: "Telegram WebApp",
    browserPreviewBadge: "Браузерный режим",
    contextLabel: "Контекст проекта",
    noProjectSelected: "Проект не выбран",
    unknownRouteTitle: "Страница не найдена",
    unknownRouteBody: "Запрошенный раздел отсутствует в текущей версии интерфейса.",
    goHome: "Вернуться на главную",
  },
  roles: {
    OWNER: {
      title: "Владелец проекта",
      description: "Управление проектом и доступными полномочиями по серверным разрешениям.",
    },
    ADMIN: {
      title: "Администратор",
      description: "Операционное управление в пределах выданных серверных прав.",
    },
    MODERATOR: {
      title: "Модератор",
      description: "Работа с обращениями, заявками и ограничениями по активным грантам.",
    },
    MEMBER: {
      title: "Участник сообщества",
      description: "Просмотр собственного статуса доступа, анкеты и наблюдений.",
    },
    APPLICANT: {
      title: "Кандидат",
      description: "Публичный обзор сообщества и статус прохождения вступления.",
    },
    VISITOR: {
      title: "Гость",
      description: "Публичный просмотр открытой информации без активной сессии.",
    },
  },
  states: {
    onboarding: {
      NOT_STARTED: "Не начато",
      IN_PROGRESS: "В процессе",
      DRAFT: "Черновик",
      SUBMITTED: "Отправлено",
      UNDER_REVIEW: "На проверке",
      APPROVED: "Одобрено",
      REJECTED: "Отклонено",
      WITHDRAWN: "Отозвано",
      EXPIRED: "Срок истёк",
    },
    grant: {
      NONE: "Нет доступа",
      PENDING: "Ожидает активации",
      GRANTED: "Доступ выдан",
      ACTIVE: "Активен",
      REVOKED: "Отозван",
      EXPIRED: "Срок истёк",
      RESTRICTED: "Ограничен",
    },
    observation: {
      PRESENT: "Подтверждено в чате",
      ABSENT: "Отсутствует в чате",
      UNKNOWN: "Внешний статус неизвестен",
    },
    publication: {
      PUBLISHED: "Опубликовано",
      UNCONFIGURED: "Не настроено",
      DRAFT: "Черновик",
    },
    project: {
      STAGED: "Подготавливается",
      ACTIVE: "Активен",
      SUSPENDED: "Приостановлен",
      DISABLED: "Отключён",
      ARCHIVED: "В архиве",
    },
    ui: {
      loading: "Загрузка данных с сервера…",
      empty: "Нет доступных записей для отображения.",
      ready: "Данные актуальны",
      error: "Не удалось выполнить запрос",
      offlineLimited: "Нет подключения к сети. Действия изменения данных недоступны.",
      unknown: "Исход операции неизвестен. Автоматический повтор отключён — проверьте состояние на сервере.",
      retry: "Повторить",
      correlationId: "Идентификатор корреляции",
      noRetryOnUnknown: "Повторная отправка заблокирована до подтверждения статуса сервером.",
    },
  },
  entry: {
    title: "Вход в GENEZIS Mini App",
    subtitle: "Авторизация и права доступа определяются исключительно сервером.",
    telegramLaunchHint: "Запустите приложение из Telegram или используйте доступный тестовый вход.",
    personaLabel: "Тестовая роль (синтетический адаптер)",
    submitBtn: "Войти в сессию",
    continueVisitorBtn: "Продолжить как гость",
    syntheticNotice: "Локальный тестовый адаптер не выдаёт полномочий на клиенте — права вычисляет сервер.",
    sessionActiveTitle: "Сессия активна",
    sessionExpiredNotice: "Сессия истекла или была отозвана. Выполните повторный вход.",
  },
  reentry: {
    title: "Подтверждение в браузере",
    subtitle: "Для защищённых действий требуется явное подтверждение через серверный вызов.",
    startBtn: "Начать проверку",
    completeBtn: "Подтвердить завершение",
    pendingNotice: "Проверка запущена и ожидает явного подтверждения сервером.",
    completedNotice: "Проверка подтверждена сервером. Обновите состояние сессии.",
    idleNotice: "Проверка ещё не запускалась.",
    verifySessionBtn: "Проверить сессию на сервере",
    backToHome: "На главную",
  },
  home: {
    permittedActionsTitle: "Разрешённые сервером действия",
    noPermittedActions: "Сервер не выдал активных действий для текущего контекста.",
    roleLabelOnlyNotice: "Название роли носит информационный характер; доступ открывается только по активным серверным правам.",
    communityStatusTitle: "Состояние сообщества",
    onboardingLabel: "Анкетное вступление",
    grantLabel: "Статус доступа (Grant)",
    observationLabel: "Фактическое наблюдение",
    observedAtLabel: "Время наблюдения",
    neverObserved: "Наблюдение ещё не зафиксировано",
    publicationLabel: "Публикация правил",
    rulesVersionLabel: "Версия правил",
    unconfiguredRulesNotice: "Правила сообщества ещё не опубликованы сервером.",
    diagnosticsTitle: "Диагностика",
    diagnosticsDeniedNotice: "Доступ к диагностике не выдан текущими полномочиями.",
    diagnosticsGrantedNotice: "Диагностика разрешена независимым грантом.",
    draftVsPublishedNotice: "Черновики и опубликованная конфигурация разделены; публикация требует серверного права.",
    openActionBtn: "Открыть",
    runPreflightBtn: "Проверить действие",
    commandLabels: {
      "CR-01.project.read.v1": {
        title: "Параметры проекта",
        description: "Просмотр серверной конфигурации выбранного проекта.",
      },
      "CR-01.project.list.v1": {
        title: "Список проектов",
        description: "Проекты с активным участием текущего пользователя.",
      },
      "CR-01.binding.stage.v1": {
        title: "Подготовка привязки бота",
        description: "Черновая настройка привязки BYOB без активации.",
      },
      "CR-01.binding.activate.v1": {
        title: "Активация привязки бота",
        description: "Перевод проверенной привязки бота в активный статус.",
      },
      "CR-01.binding.rotate.v1": {
        title: "Ротация ключа бота",
        description: "Безопасная замена учётных данных привязки бота.",
      },
      "CR-04.form.publish.v1": {
        title: "Публикация формы вступления",
        description: "Выпуск новой проверенной версии анкеты сообщества.",
      },
      "CR-07.request.decide.v1": {
        title: "Решение по заявкам",
        description: "Одобрение или отклонение заявок кандидатов.",
      },
      "CR-08.grant.grant.v1": {
        title: "Управление доступом",
        description: "Выдача и контроль прав доступа участников.",
      },
      "CR-08.restriction.apply.v1": {
        title: "Применение ограничений",
        description: "Назначение модераторских ограничений в пределах полномочий.",
      },
      "CR-09.rule.publish.v1": {
        title: "Публикация правил автоматизации",
        description: "Перевод проверенного черновика правил в активную версию.",
      },
      "CR-10.diagnostics.read.v1": {
        title: "Чтение диагностики",
        description: "Просмотр ограниченных диагностических записей по отдельному гранту.",
      },
      "CR-11.ticket.list.v1": {
        title: "Очередь обращений",
        description: "Просмотр обращений поддержки в доступных очередях.",
      },
      "CR-11.ticket.create.v1": {
        title: "Создать обращение",
        description: "Отправка обращения или апелляции в службу поддержки.",
      },
      "CR-11.appeal.review.v1": {
        title: "Рассмотрение апелляций",
        description: "Проверка обоснований и вынесение решения по апелляции.",
      },
      "CR-12.team.list.v1": {
        title: "Команда проекта",
        description: "Просмотр состава команды и активных ролей.",
      },
      "CR-12.capability.invite.v1": {
        title: "Приглашение и делегирование",
        description: "Выдача ограниченных полномочий участникам команды.",
      },
      "CR-12.capability.revoke.v1": {
        title: "Отзыв полномочий",
        description: "Немедленный отзыв выданных прав доступа.",
      },
      "CR-02.preferences.read.v1": {
        title: "Чтение настроек",
        description: "Загрузка сохранённого языка и режима снижения анимации.",
      },
      "CR-05.source.read.v1": {
        title: "Просмотр ответа об источнике",
        description: "Чтение зафиксированного ответа и статуса подтверждения источника.",
      },
      "CR-05.analytics.read.v1": {
        title: "Источники трафика",
        description: "Агрегированная аналитика источников и конверсии с политикой приватности.",
      },
      "CR-13.submission.correct.v1": {
        title: "Исправление ответа",
        description: "Версионированное исправление ответа в рамках зафиксированной анкеты.",
      },
      "CR-13.submission.delete.v1": {
        title: "Удаление ответа",
        description: "Приватное удаление ответа об источнике без влияния на членство.",
      },
      "CR-13.correction.read.v1": {
        title: "Статус исправления или удаления",
        description: "Проверка применения приватного исправления или удаления по контурам.",
      },
      "CR-02.preferences.update.v1": {
        title: "Сохранение настроек",
        description: "Обновление языка интерфейса и режима снижения анимации.",
      },
    },
  },
  unavailable: {
    title: "Раздел запланирован в следующем этапе",
    subtitle: "Текущая сборка проверяет базовую оболочку и домашние экраны ролей без имитации будущих модулей.",
    scheduledPrefix: "Этап реализации",
    backBtn: "Вернуться назад",
    features: {
      project_setup: {
        title: "Настройка проектов и ботов",
        milestone: "DEV-26",
      },
      team_management: {
        title: "Управление командой и грантами",
        milestone: "DEV-26",
      },
      onboarding_forms: {
        title: "Конструктор форм и заявок",
        milestone: "DEV-27",
      },
      moderation_console: {
        title: "Консоль модерации и правил",
        milestone: "Roadmap Task №25",
      },
      default: {
        title: "Дополнительный модуль",
        milestone: "Следующий этап",
      },
    },
  },
  settings: {
    title: "Настройки интерфейса",
    subtitle: "Язык и снижение анимации сохраняются на сервере для текущего контекста.",
    languageSectionTitle: "Язык интерфейса",
    languageHint: "Переключает все заголовки, состояния, ошибки и формат даты/времени (UTC).",
    localeRuLabel: "Русский (RU)",
    localeEnLabel: "English (EN)",
    motionSectionTitle: "Движение и анимация",
    reducedMotionLabel: "Уменьшить анимацию",
    reducedMotionDescription: "Отключает переходы и анимации, сохраняя все индикаторы загрузки, статусы и метки времени.",
    osReducedMotionActive: "Системная настройка prefers-reduced-motion: включена",
    osReducedMotionInactive: "Системная настройка prefers-reduced-motion: стандартная",
    effectiveMotionReduced: "Итоговый режим: уменьшенная анимация активна (объединяет настройку ОС/браузера и сохранённое предпочтение сервера).",
    effectiveMotionStandard: "Итоговый режим: стандартная анимация.",
    noAuthorityChangeNotice: "Изменение языка и режима анимации влияет только на отображение и никогда не изменяет роли или серверные права доступа.",
    saveBtn: "Сохранить настройки",
    savingBtn: "Сохранение…",
    refreshBtn: "Обновить с сервера",
    versionLabel: "Версия настроек",
    statusIdle: "Синхронизировано с сервером",
    statusLoading: "Загрузка настроек с сервера…",
    statusSaving: "Сохранение изменений на сервере…",
    statusSaved: "Настройки сохранены на сервере",
    statusLocalOnly: "Применено локально (гостевой режим без сессии)",
    statusConflict: "Обнаружен конфликт версий — загружено актуальное состояние сервера",
    statusError: "Ошибка сохранения настроек",
    statusOffline: "Нет сети — сохранение на сервере недоступно",
    statusUnknown: "Статус сохранения неизвестен — проверьте актуальную версию на сервере",
    conflictHint: "Ваши данные не были перезаписаны молча. Проверьте обновлённые значения с сервера и при необходимости сохраните повторно.",
    unsavedHint: "Есть несохранённые изменения.",
  },
  dialog: {
    closeLabel: "Закрыть окно",
    confirmLabel: "Подтвердить",
    cancelLabel: "Отмена",
    detailsTitle: "Сведения",
  },
  a11y: {
    mainNavigation: "Основная навигация",
    breadcrumb: "Навигационная цепочка",
    statusAnnouncementPrefix: "Статус",
    languageSwitchedRu: "Язык интерфейса переключён на русский",
    languageSwitchedEn: "Язык интерфейса переключён на английский",
    reducedMotionOn: "Режим уменьшенной анимации включён",
    reducedMotionOff: "Режим уменьшенной анимации выключен",
    loadingData: "Идёт загрузка данных",
  },
  errors: {
    INVALID_REQUEST: "Некорректные параметры запроса. Проверьте заполненные поля.",
    UNAUTHENTICATED: "Требуется авторизация. Выполните вход заново.",
    INVALID_CONTEXT: "Выбранный контекст проекта или сообщества недопустим.",
    NOT_FOUND: "Запрошенный ресурс не найден.",
    FORBIDDEN: "Недостаточно серверных прав для выполнения этого действия.",
    VERSION_CONFLICT: "Данные были изменены другим запросом. Загрузите актуальную версию и повторите действие.",
    IDEMPOTENCY_CONFLICT: "Ключ идемпотентности уже использован с другими параметрами.",
    INVALID_STATE: "Действие недоступно в текущем состоянии ресурса.",
    EXPIRED: "Срок действия запроса или операции истёк.",
    RATE_LIMITED: "Превышен лимит запросов. Повторите попытку позже.",
    TEMPORARILY_UNAVAILABLE: "Сервис временно недоступен. Повторите попытку позже.",
    STEP_UP_REQUIRED: "Для этого действия требуется дополнительное подтверждение личности.",
    STEP_UP_EXPIRED: "Срок подтверждения личности истёк. Пройдите проверку повторно.",
    APPROVAL_REQUIRED: "Требуется независимое подтверждение второго участника.",
    JIT_REQUIRED: "Требуется активный временный допуск (JIT).",
    HANDLE_UNAVAILABLE: "Указанное имя недоступно.",
    UNSUPPORTED_COMMAND_VERSION: "Версия контракта команды не поддерживается сервером.",
    UNKNOWN_COMMAND: "Запрошенная команда не зарегистрирована на сервере.",
    REGISTRY_CONFLICT: "Конфликт реестра команд сервера.",
    RULE_INVALID: "Правило не прошло проверку корректности.",
    BUDGET_EXCEEDED: "Превышен допустимый бюджет выполнения правила.",
    RULE_RECURSION_BLOCKED: "Обнаружена и заблокирована рекурсия правила.",
    RULE_DISABLED: "Выбранное правило отключено.",
    ENTITLEMENT_LIMIT: "Достигнут лимит текущего тарифного плана.",
    SESSION_EXPIRED: "Срок действия сессии истёк. Выполните повторный вход.",
    SUBMISSION_EXPIRED: "Срок действия заявки истёк.",
    ASSIGNEE_NOT_ELIGIBLE: "Выбранный исполнитель не имеет прав на это обращение.",
    MFA_REJECTED: "Проверка многофакторной аутентификации отклонена.",
    CHALLENGE_EXPIRED: "Срок действия проверки истёк. Начните заново.",
    PROOF_BOUND_TO_OTHER_OPERATION: "Подтверждение привязано к другой операции.",
    SELF_APPROVAL_DENIED: "Самостоятельное одобрение собственного запроса запрещено.",
    APPROVAL_EXPIRED: "Срок действия одобрения истёк.",
    FACTOR_REJECTED: "Фактор аутентификации отклонён.",
    LAST_FACTOR_REQUIRES_RECOVERY: "Удаление последнего фактора требует процедуры восстановления.",
    RECOVERY_NOT_ELIGIBLE: "Процедура восстановления недоступна для этого аккаунта.",
    JIT_CASE_CLOSED: "Кейс временного допуска уже закрыт.",
    AUDIT_UNAVAILABLE: "Журнал аудита недоступен; защищённые изменения заблокированы.",
    NORMALIZATION_VERSION_UNSUPPORTED: "Версия нормализации данных не поддерживается.",
    PREVIEW_REQUIRED: "Перед публикацией требуется предварительная проверка.",
    PREVIEW_EXPIRED: "Результат предварительной проверки устарел.",
    PREVIEW_MISMATCH: "Параметры не совпадают с проверенным предпросмотром.",
    GRACE_NOT_COMPLETE: "Защитный период ожидания ещё не завершён.",
    ENFORCEMENT_NOT_AUTHORIZED: "Применение меры не подтверждено серверными полномочиями.",
    UNKNOWN: "Результат операции неизвестен. Не повторяйте отправку вслепую — проверьте состояние.",
    NETWORK_OFFLINE: "Отсутствует сетевое соединение. Работа доступна только в ограниченном режиме.",
    OFFLINE_LIMITED: "Автономный ограниченный режим: изменения заблокированы до восстановления сети.",
    ASSET_NOT_FOUND: "Ресурс приложения не найден.",
    UNSUPPORTED_CONTRACT_MANIFEST: "Несовместимая версия протокола обмена с сервером.",
    NOT_READY: "Сервер временно закрыт для приёма запросов (проверка готовности).",
    SHUTTING_DOWN_DRAIN: "Сервер завершает работу и не принимает новые запросы.",
    FUTURE_ROUTE_DEV26: "Управление этим разделом будет добавлено в следующем этапе разработки.",
    BOT_TOKEN_NOT_OWNER_IDENTITY: "Токен бота не является подтверждением личности владельца.",
    INSUFFICIENT_BOT_RIGHTS: "У бота недостаточно прав в указанном чате.",
    OBSERVATION_UNCONFIRMED: "Внешнее состояние чата не подтверждено (неизвестно).",
    BOT_ALREADY_ACTIVE: "Этот бот уже активно привязан к другому проекту.",
    DELEGATION_NOT_SUBSET: "Нельзя выдать полномочие, которым не владеет отправитель.",
    CANNOT_EDIT_PUBLISHED_VERSION: "Опубликованную версию анкеты нельзя изменять; создайте новый черновик.",
    POLICY_REPLACED: "Правила сообщества были обновлены; текущая незавершённая попытка истекла.",
    COMMUNITY_NOT_FOUND: "Сообщество не найдено в текущем контексте.",
    FORM_NOT_FOUND: "Запрошенная форма или версия не найдена.",
    SUBMISSION_NOT_FOUND: "Заявка онбординга не найдена.",
    ALREADY_SUBMITTED: "Заявка уже отправлена и доступна только для чтения.",
    INVALID_CHOICE: "Выбранный вариант ответа отсутствует в зафиксированной версии анкеты.",
    OTHER_TEXT_FORBIDDEN: "Свободный текст разрешён только при выборе варианта «Другое».",
    RULES_NOT_ACCEPTED: "Для отправки заявки необходимо явно подтвердить ознакомление с правилами.",
    DEFAULT: "Произошла ошибка при обработке запроса. Повторите попытку или проверьте статус.",
  },
};

export interface Dev26ShellCopy {
  readonly navSetup: string;
  readonly navTeam: string;
  readonly navDiagnostics: string;
  readonly navBootstrap: string;
  readonly entryBootstrapBtn: string;
  readonly ownerSetupBtn: string;
  readonly ownerTeamBtn: string;
  readonly ownerDiagnosticsBtn: string;
  readonly selectedProjectPrefix: string;
  readonly setupTitle: string;
  readonly setupSubtitle: string;
  readonly setupNoProject: string;
  readonly setupBackHome: string;
  readonly setupRefreshAll: string;
  readonly setupTabsLabel: string;
  readonly tabProjects: string;
  readonly tabResources: string;
  readonly tabCustody: string;
  readonly tabBinding: string;
  readonly tabLifecycle: string;
}

export const DEV26_SHELL_COPY_RU: Dev26ShellCopy = {
  navSetup: "Настройка",
  navTeam: "Команда",
  navDiagnostics: "Диагностика",
  navBootstrap: "Первичная настройка",
  entryBootstrapBtn: "Первичная регистрация владельца",
  ownerSetupBtn: "Настройка проекта и BYOB",
  ownerTeamBtn: "Команда и полномочия",
  ownerDiagnosticsBtn: "Журнал диагностики",
  selectedProjectPrefix: "Активный проект",
  setupTitle: "Настройка проекта, ресурсов и BYOB",
  setupSubtitle:
    "Управление проектами, Telegram-ресурсами, безопасным хранением учётных данных и жизненным циклом привязки бота.",
  setupNoProject: "Выберите активный проект или создайте новый на вкладке «Проекты».",
  setupBackHome: "На главную",
  setupRefreshAll: "Обновить состояние",
  setupTabsLabel: "Разделы настройки проекта",
  tabProjects: "Проекты",
  tabResources: "Ресурсы",
  tabCustody: "Хранение токена",
  tabBinding: "Привязка бота",
  tabLifecycle: "Ротация и перенос",
};
