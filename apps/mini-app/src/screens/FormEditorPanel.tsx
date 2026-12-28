/**
 * DEV-27 Wave 2 (S3): Structured Onboarding Form Draft Editor (`FC-FORM-CONFIG`).
 *
 * Domain & security invariants:
 * - Edits structured RU + EN form sections (`Heading` 1..100, `Intro` 1..500,
 *   `Question` 1..200, `Rules` >=1, total <=2048 scalars per locale) and ordered
 *   `SourceChoices` (2..12 items, exact 1 `OTHER`, exact 1 `UNKNOWN`, unique
 *   normalized labels per locale, stable `choice_id`).
 * - Serializes sections via canonical `\n\n`-delimited plain text compatible with
 *   Frozen D2 `CR-04.form.draft.save.v1` (`additionalProperties: false`).
 * - Saving a draft NEVER modifies published versions or community current pointers.
 * - Tracks `unsaved` diff strictly against the last server ACK snapshot.
 * - Handles `409 VERSION_CONFLICT` with an explicit reload banner and never
 *   persists drafts or secrets in browser Web Storage or URL query strings.
 */
import "../components/S4R6.css";
import { S4R6Step } from "../components/S4R6Step";
import { S4DraftPreview } from "../components/S4DraftPreview";
import { useCallback, useEffect, useLayoutEffect, useId, useMemo, useRef, useState, type FormEvent } from "react";
import { isApiError } from "../api/client";
import {
  MAX_CHOICE_LABEL_SCALARS,
  MAX_CHOICES_COUNT,
  MAX_FORM_TEXT_SCALARS,
  MAX_HEADING_SCALARS,
  MAX_INTRO_SCALARS,
  MAX_QUESTION_SCALARS,
  MIN_CHOICES_COUNT,
  containsHtmlOrForbiddenControl,
  normalizeNfcTrim,
  parseFormText,
  previewFormVersion,
  readOnboardingProjection,
  saveFormDraft,
  scalarLength,
  serializeFormText,
  validateChoicesClient,
  validateFormTextClient,
  type OnboardingPanelContext,
} from "../api/onboarding";
import type {
  ApiError,
  ChoiceKind,
  FormChoiceInput,
  FormDraftSaveResult,
  OnboardingEditorProjection,
  ParsedFormText,
} from "../api/types";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge } from "../components/StatusBadge";
import { translateErrorCode, useI18n, type Locale } from "../i18n";

export interface FormEditorPanelProps
  extends Partial<Omit<OnboardingPanelContext, "tenantId" | "communityId">> {
  readonly tenantId: string;
  readonly communityId: string;
  readonly operator?: boolean;
  readonly initialFormId?: string | null;
  readonly initialDraftVersion?: number | null;
  readonly currentPublishedVersion?: number | null;
  readonly canDraft?: boolean;
  readonly canPreview?: boolean;
  readonly refreshNonce?: number;
  readonly onDraftSaved?: (res: FormDraftSaveResult) => void;
  readonly onEditState?: (state: "clean" | "dirty" | "saving") => void;
}

interface EditableChoice {
  readonly key: string;
  readonly choice_id: string;
  readonly kind: ChoiceKind;
  readonly ru: string;
  readonly en: string;
  readonly locked: boolean;
}

interface EditorSnapshotData {
  readonly ruParts: ParsedFormText;
  readonly enParts: ParsedFormText;
  readonly choices: readonly EditableChoice[];
}

interface SaveFeedback {
  readonly kind: "SUCCESS" | "CONFLICT" | "ERROR" | "OFFLINE" | "UNKNOWN";
  readonly title: string;
  readonly detail?: string;
  readonly code?: string | null;
  readonly correlationId?: string | null;
  readonly fieldErrors?: readonly string[];
}

type LoadPhase = "LOADING" | "READY" | "ERROR";

const CHOICE_KINDS: readonly ChoiceKind[] = ["KNOWN", "OTHER", "UNKNOWN"];

const DEFAULT_RU_PARTS: ParsedFormText = {
  heading: "",
  intro: "",
  question: "",
  rules_body: "",
};

const DEFAULT_EN_PARTS: ParsedFormText = {
  heading: "",
  intro: "",
  question: "",
  rules_body: "",
};

// Stable IDs shared with the server's source classification.
const sourceOptions = [
  { choice_id: "ch-telegram-channel", ru: "Telegram-канал", en: "Telegram Channel" },
  { choice_id: "ch-friend-referral", ru: "Рекомендация участника", en: "Member referral" },
  { choice_id: "ch-yt", ru: "YouTube", en: "YouTube" },
  { choice_id: "ch-partner", ru: "Партнёры", en: "Partners" },
] as const;

function createStarterChoices(): readonly EditableChoice[] {
  return [
    {
      key: "starter-1",
      ...sourceOptions[0],
      kind: "KNOWN",
      locked: false,
    },
    {
      key: "starter-2",
      choice_id: "ch-other",
      kind: "OTHER",
      ru: "Другой источник",
      en: "Other Source",
      locked: false,
    },
    {
      key: "starter-3",
      choice_id: "ch-unknown",
      kind: "UNKNOWN",
      ru: "Затрудняюсь ответить",
      en: "Prefer not to say",
      locked: false,
    },
  ];
}

function serializeSnapshot(data: EditorSnapshotData): string {
  return JSON.stringify({
    ru: data.ruParts,
    en: data.enParts,
    choices: data.choices.map((c) => ({
      id: c.choice_id,
      kind: c.kind,
      ru: c.ru,
      en: c.en,
    })),
  });
}

function toChoiceInputs(choices: readonly EditableChoice[]): FormChoiceInput[] {
  return choices.map((c) => ({
    choice_id: c.choice_id.trim(),
    label: c.ru,
    kind: c.kind,
    label_i18n: {
      ru: c.ru,
      en: c.en,
    },
  }));
}

interface FormEditorCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly reloadBtn: string;
  readonly reloadingBtn: string;
  readonly formIdLabel: string;
  readonly newFormLabel: string;
  readonly versionLabel: string;
  readonly draftVersionBadge: (ver: number) => string;
  readonly publishedBaseBadge: (ver: number) => string;
  readonly createModeBadge: string;
  readonly unsavedBadge: string;
  readonly savedSyncedBadge: string;
  readonly draftIsolationNotice: string;
  readonly noDraftCapabilityNotice: string;
  readonly loadingTitle: string;
  readonly loadingDetail: string;
  readonly ruSectionTitle: string;
  readonly enSectionTitle: string;
  readonly headingLabel: string;
  readonly headingPlaceholderRu: string;
  readonly headingPlaceholderEn: string;
  readonly introLabel: string;
  readonly introPlaceholderRu: string;
  readonly introPlaceholderEn: string;
  readonly questionLabel: string;
  readonly questionPlaceholderRu: string;
  readonly questionPlaceholderEn: string;
  readonly rulesLabel: string;
  readonly rulesPlaceholderRu: string;
  readonly rulesPlaceholderEn: string;
  readonly totalLengthLabel: (used: number, max: number) => string;
  readonly choicesSectionTitle: string;
  readonly choicesSectionHint: string;
  readonly addChoiceBtn: string;
  readonly choiceIdLabel: string;
  readonly choiceKindLabel: string;
  readonly choiceRuLabel: string;
  readonly choiceEnLabel: string;
  readonly choiceLockedBadge: string;
  readonly moveUpBtn: string;
  readonly moveDownBtn: string;
  readonly removeChoiceBtn: string;
  readonly kindLabels: Record<ChoiceKind, string>;
  readonly validationHeading: string;
  readonly saveCreateBtn: string;
  readonly saveUpdateBtn: string;
  readonly savingBtn: string;
  readonly saveSuccessTitle: (mode: "CREATE" | "UPDATE", version: number) => string;
  readonly saveSuccessDetail: (formId: string, version: number) => string;
  readonly conflictTitle: string;
  readonly conflictDetail: string;
  readonly conflictReloadBtn: string;
  readonly correlationIdLabel: string;
  readonly serverCodeLabel: string;
  readonly fieldErrorPrefixRu: string;
  readonly fieldErrorPrefixEn: string;
  readonly choiceEnRequiredMsg: (choiceId: string) => string;
  readonly validationMessages: Record<string, string>;
}

const COPY: Record<Locale, FormEditorCopy> = {
  ru: {
    title: "Редактор черновика анкеты (RU + EN)",
    subtitle:
      "Изменения сохраняются только как новый черновик (DRAFT) и не затрагивают опубликованную версию или текущие указатели сообщества.",
    reloadBtn: "Перезагрузить с сервера",
    reloadingBtn: "Загрузка…",
    formIdLabel: "Анкета",
    newFormLabel: "Новая анкета",
    versionLabel: "Версия",
    draftVersionBadge: (ver) => `Черновик v${ver} (DRAFT)`,
    publishedBaseBadge: (ver) => `База: опубликована v${ver} (новый черновик -> v${ver + 1})`,
    createModeBadge: "Режим: создание (CREATE v1)",
    unsavedBadge: "Есть несохранённые изменения",
    savedSyncedBadge: "Синхронизировано с сервером",
    draftIsolationNotice:
      "Сохранение черновика не публикует анкету и не меняет действующие правила.",
    noDraftCapabilityNotice:
      "Сохранение недоступно. Попросите администратора проекта разрешить вам редактировать анкету.",
    loadingTitle: "Загрузка состояния редактора анкеты…",
    loadingDetail: "Чтение проекции редактора и последней версии формы с сервера.",
    ruSectionTitle: "Русская локализация (RU — обязательна)",
    enSectionTitle: "Английская локализация (EN — обязательна)",
    headingLabel: "Заголовок (1–100 символов)",
    headingPlaceholderRu: "Добро пожаловать в сообщество",
    headingPlaceholderEn: "Welcome to the community",
    introLabel: "Вводный текст (1–500 символов)",
    introPlaceholderRu: "Короткое описание цели анкеты перед вступлением.",
    introPlaceholderEn: "Short introduction explaining the onboarding questionnaire.",
    questionLabel: "Вопрос об источнике (1–200 символов)",
    questionPlaceholderRu: "Откуда вы узнали о нашем сообществе?",
    questionPlaceholderEn: "How did you hear about our community?",
    rulesLabel: "Текст правил сообщества (минимум 1 символ)",
    rulesPlaceholderRu: "Соблюдайте правила сообщества и уважительное общение.",
    rulesPlaceholderEn: "Follow community guidelines and respectful communication rules.",
    totalLengthLabel: (used, max) => `Всего символов (NFC): ${used} / ${max}`,
    choicesSectionTitle: "Варианты ответа об источнике (2–12)",
    choicesSectionHint:
      "Порядок сохраняется. Обязательны ровно 1 вариант OTHER и ровно 1 вариант UNKNOWN, уникальные ID и уникальные подписи в RU и EN.",
    addChoiceBtn: "Добавить вариант",
    choiceIdLabel: "Стабильный choice_id",
    choiceKindLabel: "Тип варианта (kind)",
    choiceRuLabel: "Подпись RU (1–100)",
    choiceEnLabel: "Подпись EN (1–100)",
    choiceLockedBadge: "Опубликованный ID (заблокирован)",
    moveUpBtn: "Вверх",
    moveDownBtn: "Вниз",
    removeChoiceBtn: "Удалить",
    kindLabels: {
      KNOWN: "Известный источник (KNOWN)",
      OTHER: "Другое с полем ввода (OTHER)",
      UNKNOWN: "Затрудняюсь / Неизвестно (UNKNOWN)",
    },
    validationHeading: "Проверьте поля перед сохранением",
    saveCreateBtn: "Создать черновик (v1)",
    saveUpdateBtn: "Сохранить черновик",
    savingBtn: "Сохранение…",
    saveSuccessTitle: (mode, version) =>
      mode === "CREATE"
        ? `Черновик создан (CREATE v${version})`
        : `Черновик обновлён (UPDATE v${version})`,
    saveSuccessDetail: (formId, version) =>
      `Анкета ${formId} сохранена в статусе DRAFT (версия ${version}). Опубликованная версия не изменена.`,
    conflictTitle: "Конфликт версий (409 VERSION_CONFLICT)",
    conflictDetail:
      "Форма была изменена в другой сессии или уже перешла на более новую версию. Перезагрузите актуальное состояние с сервера перед повторным сохранением.",
    conflictReloadBtn: "Загрузить актуальную версию",
    correlationIdLabel: "ID корреляции",
    serverCodeLabel: "Код ответа сервера",
    fieldErrorPrefixRu: "RU",
    fieldErrorPrefixEn: "EN",
    choiceEnRequiredMsg: (choiceId) =>
      `Вариант ${choiceId || "?"}: требуется непустая английская подпись (EN).`,
    validationMessages: {
      "heading:REQUIRED": "Заголовок обязателен (минимум 1 символ).",
      "heading:MAX_LENGTH_100": "Заголовок не может превышать 100 символов.",
      "heading:HTML_OR_CONTROL_CHAR_FORBIDDEN":
        "Заголовок содержит запрещённые HTML-теги (<, >) или управляющие символы.",
      "intro:REQUIRED": "Вводный текст обязателен (минимум 1 символ).",
      "intro:MAX_LENGTH_500": "Вводный текст не может превышать 500 символов.",
      "intro:HTML_OR_CONTROL_CHAR_FORBIDDEN":
        "Вводный текст содержит запрещённые HTML-теги (<, >) или управляющие символы.",
      "question:REQUIRED": "Вопрос об источнике обязателен (минимум 1 символ).",
      "question:MAX_LENGTH_200": "Вопрос не может превышать 200 символов.",
      "question:HTML_OR_CONTROL_CHAR_FORBIDDEN":
        "Вопрос содержит запрещённые HTML-теги (<, >) или управляющие символы.",
      "rules_body:REQUIRED": "Текст правил обязателен (минимум 1 символ).",
      "rules_body:HTML_OR_CONTROL_CHAR_FORBIDDEN":
        "Текст правил содержит запрещённые HTML-теги (<, >) или управляющие символы.",
      "rules_text:MAX_LENGTH_2048":
        "Суммарная длина секций локали не должна превышать 2048 символов.",
      "choices:COUNT_2_TO_12": "Количество вариантов ответа должно быть от 2 до 12.",
      "choices:EXACT_ONE_UNKNOWN_REQUIRED": "Требуется ровно один вариант типа UNKNOWN.",
      "choices:EXACT_ONE_OTHER_REQUIRED": "Требуется ровно один вариант типа OTHER.",
      INVALID_ID: "Некорректный или пустой choice_id.",
      DUPLICATE_ID: "Дублирующийся choice_id.",
      RU_FORBIDDEN_CHARS: "Подпись RU содержит запрещённые HTML/управляющие символы.",
      RU_LENGTH_1_TO_100: "Подпись RU должна содержать от 1 до 100 символов.",
      RU_DUPLICATE_LABEL: "Дублирующаяся подпись RU (с учётом NFC и регистра).",
      EN_FORBIDDEN_CHARS: "Подпись EN содержит запрещённые HTML/управляющие символы.",
      EN_LENGTH_1_TO_100: "Подпись EN должна содержать от 1 до 100 символов.",
      EN_DUPLICATE_LABEL: "Дублирующаяся подпись EN (с учётом NFC и регистра).",
    },
  },
  en: {
    title: "Form Draft Editor (RU + EN)",
    subtitle:
      "Saves strictly as a DRAFT revision without modifying any published version or active community pointers.",
    reloadBtn: "Reload from server",
    reloadingBtn: "Loading…",
    formIdLabel: "Form",
    newFormLabel: "New Form",
    versionLabel: "Version",
    draftVersionBadge: (ver) => `Draft v${ver} (DRAFT)`,
    publishedBaseBadge: (ver) => `Base: Published v${ver} (next draft -> v${ver + 1})`,
    createModeBadge: "Mode: Create (CREATE v1)",
    unsavedBadge: "Unsaved local changes",
    savedSyncedBadge: "Synced with server",
    draftIsolationNotice:
      "Saving a draft does not publish the form or change the current rules.",
    noDraftCapabilityNotice:
      "Saving is unavailable. Ask a project administrator for permission to edit this form.",
    loadingTitle: "Loading form editor state…",
    loadingDetail: "Fetching authoritative editor projection and latest form revision.",
    ruSectionTitle: "Russian Localization (RU — required)",
    enSectionTitle: "English Localization (EN — required)",
    headingLabel: "Heading (1–100 chars)",
    headingPlaceholderRu: "Добро пожаловать в сообщество",
    headingPlaceholderEn: "Welcome to the community",
    introLabel: "Intro (1–500 chars)",
    introPlaceholderRu: "Короткое описание цели анкеты перед вступлением.",
    introPlaceholderEn: "Short introduction explaining the onboarding questionnaire.",
    questionLabel: "Source question (1–200 chars)",
    questionPlaceholderRu: "Откуда вы узнали о нашем сообществе?",
    questionPlaceholderEn: "How did you hear about our community?",
    rulesLabel: "Community rules text (at least 1 char)",
    rulesPlaceholderRu: "Соблюдайте правила сообщества и уважительное общение.",
    rulesPlaceholderEn: "Follow community guidelines and respectful communication rules.",
    totalLengthLabel: (used, max) => `Total scalars (NFC): ${used} / ${max}`,
    choicesSectionTitle: "Source Choices (2–12)",
    choicesSectionHint:
      "Order is preserved. Requires exactly 1 OTHER and 1 UNKNOWN choice, unique choice_id values, and unique RU & EN labels.",
    addChoiceBtn: "Add choice",
    choiceIdLabel: "Stable choice_id",
    choiceKindLabel: "Choice kind",
    choiceRuLabel: "RU label (1–100)",
    choiceEnLabel: "EN label (1–100)",
    choiceLockedBadge: "Published ID (locked)",
    moveUpBtn: "Move up",
    moveDownBtn: "Move down",
    removeChoiceBtn: "Remove",
    kindLabels: {
      KNOWN: "Known source (KNOWN)",
      OTHER: "Other with free text (OTHER)",
      UNKNOWN: "Unknown / Prefer not to say (UNKNOWN)",
    },
    validationHeading: "Validation issues",
    saveCreateBtn: "Create Draft (v1)",
    saveUpdateBtn: "Save Draft",
    savingBtn: "Saving…",
    saveSuccessTitle: (mode, version) =>
      mode === "CREATE"
        ? `Draft created (CREATE v${version})`
        : `Draft updated (UPDATE v${version})`,
    saveSuccessDetail: (formId, version) =>
      `Form ${formId} persisted as DRAFT (version ${version}). Published version remains unchanged.`,
    conflictTitle: "Version conflict (409 VERSION_CONFLICT)",
    conflictDetail:
      "The form advanced in another session or revision. Reload the latest version from the server before saving again.",
    conflictReloadBtn: "Reload latest version",
    correlationIdLabel: "Correlation ID",
    serverCodeLabel: "Server code",
    fieldErrorPrefixRu: "RU",
    fieldErrorPrefixEn: "EN",
    choiceEnRequiredMsg: (choiceId) =>
      `Choice ${choiceId || "?"}: non-empty English (EN) label is required.`,
    validationMessages: {
      "heading:REQUIRED": "Heading is required (at least 1 character).",
      "heading:MAX_LENGTH_100": "Heading cannot exceed 100 characters.",
      "heading:HTML_OR_CONTROL_CHAR_FORBIDDEN":
        "Heading contains forbidden HTML angle brackets (<, >) or control characters.",
      "intro:REQUIRED": "Intro is required (at least 1 character).",
      "intro:MAX_LENGTH_500": "Intro cannot exceed 500 characters.",
      "intro:HTML_OR_CONTROL_CHAR_FORBIDDEN":
        "Intro contains forbidden HTML angle brackets (<, >) or control characters.",
      "question:REQUIRED": "Source question is required (at least 1 character).",
      "question:MAX_LENGTH_200": "Source question cannot exceed 200 characters.",
      "question:HTML_OR_CONTROL_CHAR_FORBIDDEN":
        "Source question contains forbidden HTML angle brackets (<, >) or control characters.",
      "rules_body:REQUIRED": "Rules text is required (at least 1 character).",
      "rules_body:HTML_OR_CONTROL_CHAR_FORBIDDEN":
        "Rules text contains forbidden HTML angle brackets (<, >) or control characters.",
      "rules_text:MAX_LENGTH_2048":
        "Combined localized form text cannot exceed 2048 Unicode scalars.",
      "choices:COUNT_2_TO_12": "Number of source choices must be between 2 and 12.",
      "choices:EXACT_ONE_UNKNOWN_REQUIRED": "Exactly one UNKNOWN choice is required.",
      "choices:EXACT_ONE_OTHER_REQUIRED": "Exactly one OTHER choice is required.",
      INVALID_ID: "Invalid or empty choice_id.",
      DUPLICATE_ID: "Duplicate choice_id.",
      RU_FORBIDDEN_CHARS: "RU label contains forbidden HTML or control characters.",
      RU_LENGTH_1_TO_100: "RU label must be between 1 and 100 characters.",
      RU_DUPLICATE_LABEL: "Duplicate RU label (case/NFC normalized).",
      EN_FORBIDDEN_CHARS: "EN label contains forbidden HTML or control characters.",
      EN_LENGTH_1_TO_100: "EN label must be between 1 and 100 characters.",
      EN_DUPLICATE_LABEL: "Duplicate EN label (case/NFC normalized).",
    },
  },
};

function formatClientValidationError(rawCode: string, copy: FormEditorCopy, prefix?: string): string {
  const direct = copy.validationMessages[rawCode];
  if (direct) {
    return prefix ? `${prefix}: ${direct}` : direct;
  }
  if (rawCode.startsWith("choice:")) {
    const parts = rawCode.split(":");
    const choiceId = parts[1] || "?";
    const reasonKey = parts[2] || rawCode;
    const translated = copy.validationMessages[reasonKey] ?? reasonKey;
    return `${choiceId}: ${translated}`;
  }
  return prefix ? `${prefix}: ${rawCode}` : rawCode;
}

const operatorCopy: Record<Locale, FormEditorCopy> = {
  ru: {
    ...COPY.ru,
    title: "Анкета для вступления",
    subtitle:
      "Заполните оба перевода и добавьте варианты ответа. Участники увидят изменения после публикации.",
    reloadBtn: "Загрузить заново",
    loadingTitle: "Загружаем анкету…",
    loadingDetail: "",
    ruSectionTitle: "На русском",
    enSectionTitle: "На английском",
    headingLabel: "Заголовок",
    introLabel: "Приветствие",
    questionLabel: "Вопрос об источнике",
    rulesLabel: "Правила сообщества",
    totalLengthLabel: (n, max) => `Всего символов ${n} / ${max}`,
    choicesSectionTitle: "Варианты ответа",
    choicesSectionHint:
      "От 2 до 12 вариантов без повторов. Оставьте один свободный ответ и один ответ «Затрудняюсь».",
    choiceIdLabel: "Код варианта",
    choiceKindLabel: "Тип ответа",
    choiceRuLabel: "По-русски",
    choiceEnLabel: "По-английски",
    choiceLockedBadge: "Тип закреплён",
    kindLabels: { KNOWN: "Готовый ответ", OTHER: "Свободный ответ", UNKNOWN: "Затрудняюсь" },
    saveCreateBtn: "Создать черновик",
    saveSuccessTitle: (_, n) => `Черновик №${n} сохранён`,
    saveSuccessDetail: () =>
      "Откройте «Версии и публикация», чтобы посмотреть сохранённую анкету перед публикацией.",
    conflictTitle: "Анкета изменилась",
    conflictDetail: "Скопируйте свои правки перед загрузкой новой версии.",
    validationMessages: {
      ...COPY.ru.validationMessages,
      "choices:EXACT_ONE_UNKNOWN_REQUIRED": "Оставьте один ответ «Затрудняюсь».",
      "choices:EXACT_ONE_OTHER_REQUIRED": "Оставьте один свободный ответ.",
      INVALID_ID: "Проверьте код варианта.",
      DUPLICATE_ID: "Код варианта повторяется.",
      RU_DUPLICATE_LABEL: "Русский текст варианта повторяется.",
      EN_DUPLICATE_LABEL: "Английский текст варианта повторяется.",
    },
  },
  en: {
    ...COPY.en,
    title: "Membership form",
    subtitle: "Complete both translations and add answer choices. Members only see published changes.",
    loadingTitle: "Loading form…",
    loadingDetail: "",
    reloadBtn: "Reload",
    ruSectionTitle: "Russian",
    enSectionTitle: "English",
    choicesSectionTitle: "Answers",
    choicesSectionHint: "Use 2–12 distinct answers, including one free response and one unsure option.",
    choiceIdLabel: "Answer code",
    choiceKindLabel: "Answer type",
    choiceLockedBadge: "Type locked",
    kindLabels: { KNOWN: "Preset answer", OTHER: "Free response", UNKNOWN: "Unsure" },
    totalLengthLabel: (n, max) => `Characters ${n} / ${max}`,
    saveCreateBtn: "Create draft",
    saveSuccessTitle: (_, n) => `Draft #${n} saved`,
    saveSuccessDetail: () => "Open Versions and publishing to preview the saved form.",
    conflictTitle: "Form changed",
    conflictDetail: "Copy your changes before reloading the latest version.",
    validationMessages: {
      ...COPY.en.validationMessages,
      "choices:EXACT_ONE_UNKNOWN_REQUIRED": "Include one unsure answer.",
      "choices:EXACT_ONE_OTHER_REQUIRED": "Include one free response.",
      INVALID_ID: "Check the answer code.",
      DUPLICATE_ID: "Duplicate answer code.",
      RU_DUPLICATE_LABEL: "Duplicate Russian label.",
      EN_DUPLICATE_LABEL: "Duplicate English label.",
    },
  },
};

export function FormEditorPanel(props: FormEditorPanelProps) {
  // Replace all in-memory fields before rendering another project, even while its read is pending.
  return <ScopedFormEditor key={JSON.stringify([props.tenantId, props.communityId, !!props.operator])} {...props} />;
}

function ScopedFormEditor({
  operator = false,
  tenantId,
  communityId,
  locale: localeProp,
  initialFormId = null,
  initialDraftVersion = null,
  currentPublishedVersion = null,
  canDraft: canDraftProp,
  canPreview: canPreviewProp,
  refreshNonce = 0,
  onAuthorityRefresh,
  onDraftSaved,
  onEditState,
}: FormEditorPanelProps) {
  const { locale: i18nLocale } = useI18n();
  const effectiveLocale: Locale = localeProp ?? i18nLocale;
  const copy = (operator ? operatorCopy : COPY)[effectiveLocale];
  const [trial, previewTrial] = useState<"ru" | "en">();
  const [section, selectSection] = useState(0);
  const [attempted, attempt] = useState(false);
  const ru = effectiveLocale === "ru";
  const sections = ru ? ["Русский", "English", "Ответы"] : ["Russian", "English", "Answers"];

  const ChoiceOptions = operator ? "details" : "div";
  const editorHeading = useRef<HTMLHeadingElement>(null);
  const sectionButtons = useRef<HTMLDivElement>(null);
  const headingId = useId();
  const ruHeadingFieldId = useId();
  const ruIntroFieldId = useId();
  const ruQuestionFieldId = useId();
  const ruRulesFieldId = useId();
  const enHeadingFieldId = useId();
  const enIntroFieldId = useId();
  const enQuestionFieldId = useId();
  const enRulesFieldId = useId();

  const [loadPhase, setLoadPhase] = useState<LoadPhase>("LOADING");
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [reloading, setReloading] = useState<boolean>(false);

  const [editorProjection, setEditorProjection] = useState<OnboardingEditorProjection | null>(
    null,
  );
  const [serverFormId, setServerFormId] = useState<string | null>(initialFormId);
  const [serverVersion, setServerVersion] = useState<number>(
    initialDraftVersion ?? currentPublishedVersion ?? 1,
  );
  const [hasExistingForm, setHasExistingForm] = useState<boolean>(Boolean(initialFormId));
  const [activeDraftVersion, setActiveDraftVersion] = useState<number | null>(initialDraftVersion);
  const [publishedVersion, setPublishedVersion] = useState<number | null>(currentPublishedVersion);

  const [ruParts, setRuParts] = useState<ParsedFormText>(DEFAULT_RU_PARTS);
  const [enParts, setEnParts] = useState<ParsedFormText>(DEFAULT_EN_PARTS);
  const [editingChoice, editChoice] = useState<string | null>(null);
  const [choices, setChoices] = useState<readonly EditableChoice[]>(() => createStarterChoices());
  const [savedSnapshot, setSavedSnapshot] = useState<string>("");

  const [saving, setSaving] = useState<boolean>(false);
  const [saveFeedback, setSaveFeedback] = useState<SaveFeedback | null>(null);

  useEffect(() => {
    if (operator && saveFeedback) editorHeading.current?.scrollIntoView({block: "start"});
  }, [operator, saveFeedback]);

  const requestSeqRef = useRef<number>(0);
  const choiceCounterRef = useRef<number>(4);
  const mounted = useRef(false);
  const [denied, setDenied] = useState(false);
  const dirty = useRef(false);
  const initialized = useRef(false);
  useLayoutEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      requestSeqRef.current++;
    };
  }, []);

  const initialFormIdRef = useRef<string | null>(initialFormId);
  const initialDraftVersionRef = useRef<number | null>(initialDraftVersion);
  const currentPublishedVersionRef = useRef<number | null>(currentPublishedVersion);
  const canPreviewPropRef = useRef<boolean | undefined>(canPreviewProp);
  const serverFormIdRef = useRef<string | null>(serverFormId);
  const serverVersionRef = useRef<number>(serverVersion);
  const hasExistingFormRef = useRef<boolean>(hasExistingForm);

  initialFormIdRef.current = initialFormId;
  initialDraftVersionRef.current = initialDraftVersion;
  currentPublishedVersionRef.current = currentPublishedVersion;
  canPreviewPropRef.current = canPreviewProp;
  serverFormIdRef.current = serverFormId;
  serverVersionRef.current = serverVersion;
  hasExistingFormRef.current = hasExistingForm;

  const loadEditorState = useCallback(
    async (silent = false, preserveLocalIfUnchanged = false, accessOnly = false) => {
      const seq = requestSeqRef.current + 1;
      requestSeqRef.current = seq;

      if (silent) {
        setReloading(true);
      } else {
        setLoadPhase("LOADING");
        setLoadError(null);
      }

      try {
        const projEnv = await readOnboardingProjection({
          scope: { kind: "TENANT", tenant_id: tenantId },
          community_id: communityId,
          view: "EDITOR",
        });
        if (requestSeqRef.current !== seq) {
          return;
        }
        const editor = projEnv.result.editor ?? null;
        if ((operator || accessOnly || editor) &&
            (editor?.community_id !== communityId || !editor.capabilities)) throw Error();
        if (accessOnly || (preserveLocalIfUnchanged && dirty.current)) {
          // Never advance the local CAS version or replace edits on a permission check.
          setEditorProjection(editor);
          setDenied(editor?.capabilities.can_draft !== true);
          setLoadError(null);
          return;
        }
        setDenied(false);
        setEditorProjection(editor);

        const resolvedFormId = editor?.active_form_id ?? initialFormIdRef.current ?? null;
        const rawDraftVer =
          editor?.active_draft_version ?? initialDraftVersionRef.current ?? null;
        const resolvedPubVer =
          editor?.current_published_version ?? currentPublishedVersionRef.current ?? null;
        const hasNewerDraft =
          rawDraftVer !== null && (resolvedPubVer === null || rawDraftVer > resolvedPubVer);
        const resolvedDraftVer = hasNewerDraft ? rawDraftVer : null;
        const versionToLoad = resolvedDraftVer ?? resolvedPubVer;
        const allowedPreview =
          editor?.capabilities.can_preview ?? canPreviewPropRef.current ?? true;

        const prevFormId = serverFormIdRef.current;
        setServerFormId(resolvedFormId);
        serverFormIdRef.current = resolvedFormId;
        setActiveDraftVersion(resolvedDraftVer);
        setPublishedVersion(resolvedPubVer);

        const alreadyAtSameVersion =
          preserveLocalIfUnchanged &&
          resolvedFormId !== null &&
          versionToLoad !== null &&
          resolvedFormId === prevFormId &&
          versionToLoad === serverVersionRef.current &&
          hasExistingFormRef.current;

        if (alreadyAtSameVersion) {
          setLoadError(null);
          setLoadPhase("READY");
          return;
        }

        if (resolvedFormId && versionToLoad !== null && allowedPreview) {
          const prevEnv = await previewFormVersion({
            scope: { kind: "TENANT", tenant_id: tenantId },
            form_id: resolvedFormId,
            form_version: versionToLoad,
          });
          if (requestSeqRef.current !== seq) {
            return;
          }
          if (preserveLocalIfUnchanged && dirty.current) return;
          const preview = prevEnv.result;
          const ruParsed =
            parseFormText(preview.rules_i18n?.ru ?? preview.rules_text) ?? DEFAULT_RU_PARTS;
          const enParsed =
            parseFormText(preview.rules_i18n?.en ?? preview.rules_text) ?? DEFAULT_EN_PARTS;
          const lockPublishedIds = resolvedPubVer !== null;
          const loadedChoices: EditableChoice[] = preview.choices.map((c, idx) => ({
            key: `loaded-${c.choice_id}-${idx}`,
            choice_id: c.choice_id,
            kind: c.kind,
            ru: c.label_i18n?.ru ?? c.label,
            en: c.label_i18n?.en ?? "",
            locked: lockPublishedIds,
          }));

          const snap = serializeSnapshot({
            ruParts: ruParsed,
            enParts: enParsed,
            choices: loadedChoices,
          });
          setRuParts(ruParsed);
          setEnParts(enParsed);
          setChoices(loadedChoices);
          setServerVersion(preview.version);
          serverVersionRef.current = preview.version;
          setHasExistingForm(true);
          hasExistingFormRef.current = true;
          setSavedSnapshot(snap);
        } else if (!preserveLocalIfUnchanged) {
          const starterChoices = createStarterChoices();
          const starterSnap = serializeSnapshot({
            ruParts: DEFAULT_RU_PARTS,
            enParts: DEFAULT_EN_PARTS,
            choices: starterChoices,
          });
          setRuParts(DEFAULT_RU_PARTS);
          setEnParts(DEFAULT_EN_PARTS);
          setChoices(starterChoices);
          setServerVersion(1);
          serverVersionRef.current = 1;
          const exists = Boolean(resolvedFormId);
          setHasExistingForm(exists);
          hasExistingFormRef.current = exists;
          setSavedSnapshot(starterSnap);
        }

        setLoadError(null);
        setLoadPhase("READY");
      } catch (err: unknown) {
        if (requestSeqRef.current !== seq) {
          return;
        }
        const apiErr: ApiError = isApiError(err)
          ? err
          : {
              code: "UNKNOWN",
              correlation_id: null,
              retryable: false,
              httpStatus: 0,
              offline: false,
              unknown: true,
            };
        if (accessOnly || (preserveLocalIfUnchanged && dirty.current)) {
          setDenied(true);
          setLoadError(apiErr);
          return;
        }
        setLoadError(apiErr);
        if (!silent || apiErr.httpStatus === 401 || apiErr.httpStatus === 403) {
          setLoadPhase("ERROR");
        }
      } finally {
        if (requestSeqRef.current === seq) {
          setReloading(false);
        }
      }
    },
    [tenantId, communityId, operator],
  );

  useEffect(() => {
    const refresh = initialized.current;
    void loadEditorState(refresh, refresh);
  }, [tenantId, communityId, refreshNonce, loadEditorState]);

  const currentSnapshot = useMemo(
    () => serializeSnapshot({ ruParts, enParts, choices }),
    [ruParts, enParts, choices],
  );
  const isUnsaved = loadPhase === "READY" && currentSnapshot !== savedSnapshot;
  useLayoutEffect(() => {
    initialized.current = loadPhase === "READY";
    dirty.current = isUnsaved;
  }, [loadPhase, isUnsaved]);
  useEffect(() => {
    onEditState?.(saving ? "saving" : isUnsaved ? "dirty" : "clean");
  }, [saving, isUnsaved, onEditState]);

  const ruTotalScalars = useMemo(() => scalarLength(serializeFormText(ruParts)), [ruParts]);
  const enTotalScalars = useMemo(() => scalarLength(serializeFormText(enParts)), [enParts]);

  const validation = useMemo(() => {
    const messages: string[] = [];
    const issues: { section: number; id: string; message: string }[] = [];
    const forbidden = ru ? "Уберите <, > и управляющие символы." : "Remove <, > and control characters.";
    const required = ru
      ? { heading: "Введите заголовок.", intro: "Добавьте вступление.", question: "Введите вопрос.", rules_body: "Добавьте правила." }
      : { heading: "Enter a title.", intro: "Add an introduction.", question: "Enter a question.", rules_body: "Add rules." };

    for (const [index, parts] of [ruParts, enParts].entries()) {
      const fields: Record<string, string> = index === 0
        ? { heading: ruHeadingFieldId, intro: ruIntroFieldId, question: ruQuestionFieldId, rules_body: ruRulesFieldId }
        : { heading: enHeadingFieldId, intro: enIntroFieldId, question: enQuestionFieldId, rules_body: enRulesFieldId };
      for (const code of validateFormTextClient(parts)) {
        if (!operator) {
          messages.push(formatClientValidationError(code, copy, index === 0 ? copy.fieldErrorPrefixRu : copy.fieldErrorPrefixEn));
          continue;
        }
        const [field, reason] = code.split(":");
        const limit = reason.split("_").pop();
        const message = field === "rules_text"
          ? (ru ? "Сократите весь текст до 2048 символов." : "Keep the whole text within 2048 characters.")
          : reason === "REQUIRED" ? required[field as keyof typeof required]
          : reason.startsWith("MAX_LENGTH_") ? (ru ? `Не более ${limit} символов.` : `Use at most ${limit} characters.`)
          : forbidden;
        issues.push({ section: index, id: fields[field] ?? fields.rules_body, message });
      }
    }

    const inputs = toChoiceInputs(choices);
    for (const code of validateChoicesClient(inputs)) {
      if (!operator) {
        messages.push(formatClientValidationError(code, copy));
        continue;
      }
      if (code.startsWith("choices:")) {
        const kind = code.includes("UNKNOWN") ? "UNKNOWN" : "OTHER";
        const matches = choices.filter(c => c.kind === kind && !c.locked);
        const target = matches.at(-1) ?? choices.find(c => !c.locked);
        const id = target && !code.includes("COUNT") ? `choice-kind-${target.key}` : headingId + "-add";
        issues.push({ section: 2, id, message: copy.validationMessages[code] });
        continue;
      }
      const reason = code.slice(code.lastIndexOf(":") + 1);
      const id = code.slice(7, code.lastIndexOf(":"));
      const matches = choices.filter(c => c.choice_id.trim() === id);
      const target = matches.find(c => !c.locked && reason === "DUPLICATE_ID" && c !== matches[0])
        ?? matches.find(c => !c.locked) ?? matches[0];
      const field = reason.startsWith("RU_") ? "ru" : reason.startsWith("EN_") ? "en" : "id";
      const message = reason.endsWith("FORBIDDEN_CHARS") ? forbidden
        : reason.endsWith("LENGTH_1_TO_100") ? (ru ? "Введите от 1 до 100 символов." : "Enter 1 to 100 characters.")
        : copy.validationMessages[reason];
      issues.push({ section: 2, id: `choice-${field}-${target.key}`, message });
    }
    for (const ch of choices) {
      if (!normalizeNfcTrim(ch.en) && !containsHtmlOrForbiddenControl(ch.en)) {
        if (operator) issues.push({ section: 2, id: `choice-en-${ch.key}`,
          message: ru ? "Добавьте английский перевод." : "Add the English translation." });
        else messages.push(copy.choiceEnRequiredMsg(ch.choice_id));
      }
    }
    // Missing English labels are checked separately. Keep focus in visual order.
    if (issues.some(item => item.section === 2)) {
      const order = [headingId + "-add", ...choices.flatMap(c =>
        ["id", "kind", "ru", "en"].map(field => `choice-${field}-${c.key}`)
      )];
      issues.sort((a, b) => a.section - b.section || order.indexOf(a.id) - order.indexOf(b.id));
    }
    return { messages, issues };
  }, [ruParts, enParts, choices, copy, operator, ru, headingId,
    ruHeadingFieldId, ruIntroFieldId, ruQuestionFieldId, ruRulesFieldId,
    enHeadingFieldId, enIntroFieldId, enQuestionFieldId, enRulesFieldId]);

  const clientValidationErrors = validation.messages;
  const issue = attempted && validation.issues.find(item => item.section === section);
  const invalidProps = (id: string) => issue && issue.id === id
    ? { "aria-invalid": true, "aria-describedby": id + "-error" } : {};
  const hint = (id: string) => issue && issue.id === id && (
    <p id={id + "-error"} role="alert" data-testid="form-editor-validation-errors"
      className="text-sm" style={{ margin: "4px 0 0", fontWeight: 600 }}>{issue.message}</p>
  );

  const effectiveCanDraft = !denied && (operator
    ? canDraftProp === true && editorProjection?.capabilities.can_draft === true
    : editorProjection?.capabilities.can_draft ?? canDraftProp ?? true);

  const updateChoice = useCallback(
    (index: number, patch: Partial<Omit<EditableChoice, "key">>) => {
      setChoices((prev) =>
        prev.map((item, idx) => (idx === index ? { ...item, ...patch } : item)),
      );
    },
    [],
  );

  const moveChoice = useCallback((index: number, delta: -1 | 1) => {
    setChoices((prev) => {
      const target = index + delta;
      if (target < 0 || target >= prev.length) {
        return prev;
      }
      const next = [...prev];
      const moved = next[index];
      next[index] = next[target];
      next[target] = moved;
      return next;
    });
  }, []);

  const addChoice = useCallback(() => {
    setChoices((prev) => {
      if (prev.length >= MAX_CHOICES_COUNT) {
        return prev;
      }
      const existingIds = new Set(prev.map((c) => c.choice_id));
      let nextNum = choiceCounterRef.current;
      let candidateId = `ch-source-${nextNum}`;
      while (existingIds.has(candidateId)) {
        nextNum += 1;
        candidateId = `ch-source-${nextNum}`;
      }
      choiceCounterRef.current = nextNum + 1;
      return [
        ...prev,
        {
          key: `added-${nextNum}-${Date.now()}`,
          choice_id: candidateId,
          kind: "KNOWN",
          ru: "",
          en: "",
          locked: false,
        },
      ];
    });
  }, []);

  const removeChoice = useCallback((index: number) => {
    setChoices((prev) => {
      if (prev.length <= MIN_CHOICES_COUNT) {
        return prev;
      }
      return prev.filter((_, idx) => idx !== index);
    });
  }, []);

  const handleSaveSubmit = async (ev: FormEvent<HTMLFormElement>) => {
    ev.preventDefault();
    if (saving || reloading || !effectiveCanDraft) {
      return;
    }

    if (operator) {
      attempt(true);
      const first = validation.issues[0];
      if (first) {
        selectSection(first.section);
        editChoice(choices.find(c => ["id", "kind", "ru", "en"].some(
          field => first.id === `choice-${field}-${c.key}`))?.key ?? null);
        const form = ev.currentTarget;
        requestAnimationFrame(() => {
          const field = document.getElementById(first.id);
          if (!field || !form.contains(field)) return;
          const details = field.closest("details");
          if (details) details.open = true;
          field.focus({ preventScroll: true });
          field.scrollIntoView({ block: "center" });
        });
        return;
      }
    }
    const writeMode = hasExistingForm ? "UPDATE" : "CREATE";
    const expectedVersion = hasExistingForm ? Math.max(1, serverVersion) : 1;
    const ruWire = serializeFormText(ruParts);
    const enWire = serializeFormText(enParts);
    const payloadChoices = toChoiceInputs(choices);

    setSaving(true);
    setSaveFeedback(null);

    try {
      const envelope = await saveFormDraft({
        scope: { kind: "TENANT", tenant_id: tenantId },
        community_id: communityId,
        write_mode: writeMode,
        choices: payloadChoices,
        rules_text: ruWire,
        rules_i18n: {
          ru: ruWire,
          en: enWire,
        },
        expected_version: expectedVersion,
      });

      if (!mounted.current) return;
      const res = envelope.result;
      serverFormIdRef.current = res.form_id;
      serverVersionRef.current = res.version;
      hasExistingFormRef.current = true;
      setServerFormId(res.form_id);
      setServerVersion(res.version);
      setActiveDraftVersion(res.version);
      setHasExistingForm(true);
      setSavedSnapshot(currentSnapshot);
      if (operator) attempt(false);
      setSaveFeedback({
        kind: "SUCCESS",
        title: copy.saveSuccessTitle(res.write_mode, res.version),
        detail: copy.saveSuccessDetail(res.form_id, res.version),
        correlationId: envelope.correlation_id || null,
      });

      onDraftSaved?.(res);
      if (onAuthorityRefresh) {
        try {
          await onAuthorityRefresh();
        } catch {
          // Host refresh errors do not overwrite confirmed draft commit feedback.
        }
      }
    } catch (err: unknown) {
      if (!mounted.current) return;
      if (isApiError(err)) {
        if (err.httpStatus === 403) {
          setDenied(true);
          setLoadError(null);
          editorHeading.current?.scrollIntoView({ block: "start" });
          return;
        }
        if (err.unknown) {
          setSaveFeedback({
            kind: "UNKNOWN",
            title: translateErrorCode("UNKNOWN", effectiveLocale),
            code: "UNKNOWN",
            correlationId: err.correlation_id,
          });
        } else if (err.offline) {
          setSaveFeedback({
            kind: "OFFLINE",
            title: translateErrorCode("NETWORK_OFFLINE", effectiveLocale),
            code: "NETWORK_OFFLINE",
            correlationId: err.correlation_id,
          });
        } else if (err.code.toUpperCase() === "VERSION_CONFLICT") {
          setSaveFeedback({
            kind: "CONFLICT",
            title: copy.conflictTitle,
            detail: copy.conflictDetail,
            code: err.code,
            correlationId: err.correlation_id,
          });
        } else {
          const serverFieldLines = (err.field_errors ?? []).map(
            (fe) => `${fe.field}: ${fe.reason}`,
          );
          setSaveFeedback({
            kind: "ERROR",
            title: translateErrorCode(err.code, effectiveLocale),
            detail: operator ? undefined : `${copy.serverCodeLabel}: ${err.code.toUpperCase()}`,
            code: err.code,
            correlationId: err.correlation_id,
            fieldErrors: operator ? [] : serverFieldLines,
          });
        }
      } else {
        setSaveFeedback({
          kind: "ERROR",
          title: translateErrorCode("DEFAULT", effectiveLocale),
          code: "DEFAULT",
          correlationId: null,
        });
      }
    } finally {
      setSaving(false);
    }
  };

  const combinedValidationMessages = useMemo<readonly string[]>(() => {
    const out = [...clientValidationErrors];
    if (saveFeedback?.fieldErrors) {
      for (const fe of saveFeedback.fieldErrors) {
        if (!out.includes(fe)) {
          out.push(fe);
        }
      }
    }
    return out;
  }, [clientValidationErrors, saveFeedback]);

  return (
    <section data-s4r6=""
      className="form-editor-panel stack-md"
      data-testid="form-editor-panel"
      aria-labelledby={headingId}
    >
      {operator ? (
        <div className="stack-sm">
          <h2 ref={editorHeading} id={headingId}>{copy.title}</h2>
          <p className="text-sm text-muted">{copy.subtitle}</p>
          <div className="row-between ft-draft-state">
            <span role="status">
              {isUnsaved
                ? <StatusBadge tone="warn" label={ru ? "Не сохранено" : "Unsaved"} testId="form-editor-unsaved-badge" />
                : loadPhase !== "READY" || reloading ? null
                : <span className="text-sm text-muted">{serverFormId
                    ? (ru ? "Сохранено" : "Saved")
                    : (ru ? "Новая анкета" : "New form")}</span>}
            </span>
          </div>
        </div>
      ) : <div className="card stack-sm">
        <div className="row-between">
          <div style={{ minWidth: 0 }}>
            <h2 id={headingId} style={{ margin: 0, fontSize: "1.15rem" }}>
              {copy.title}
            </h2>
            <p className="text-muted text-sm" style={{ margin: "4px 0 0" }}>
              {copy.subtitle}
            </p>
          </div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="form-editor-reload-top-btn"
            disabled={loadPhase === "LOADING" || reloading || saving || (isUnsaved && !effectiveCanDraft)}
            onClick={() => void loadEditorState(loadPhase === "READY")}
          >
            {reloading ? copy.reloadingBtn : copy.reloadBtn}
          </button>
        </div>

        <div className="row-wrap">
          <span
            className="status-badge status-badge--neutral"
            data-testid="form-editor-form-id"
          >
            {copy.formIdLabel}:{" "}
            {serverFormId ? (
              <code data-testid="form-editor-form-id-value">{serverFormId}</code>
            ) : (
              copy.newFormLabel
            )}
          </span>

          <StatusBadge
            tone={activeDraftVersion !== null ? "info" : publishedVersion !== null ? "ok" : "neutral"}
            label={
              activeDraftVersion !== null
                ? copy.draftVersionBadge(activeDraftVersion)
                : publishedVersion !== null
                  ? copy.publishedBaseBadge(publishedVersion)
                  : copy.createModeBadge
            }
            testId="form-editor-version-badge"
          />

          {isUnsaved ? (
            <StatusBadge
              tone="warn"
              icon="!"
              label={copy.unsavedBadge}
              testId="form-editor-unsaved-badge"
            />
          ) : (
            loadPhase === "READY" && (
              <StatusBadge
                tone="ok"
                icon="✓"
                label={copy.savedSyncedBadge}
                testId="form-editor-synced-badge"
              />
            )
          )}
        </div>

        <p className="text-xs text-muted" style={{ margin: 0 }}>
          • {copy.draftIsolationNotice}
        </p>

      </div>}

      {loadPhase === "READY" && !effectiveCanDraft && (
        <div className="stack-sm" data-testid="form-editor-no-capability">
          <p role="alert">{loadError && loadError.httpStatus !== 403
            ? (ru ? "Не удалось проверить доступ. Повторите попытку." : "Could not check access. Try again.")
            : copy.noDraftCapabilityNotice}</p>
          {isUnsaved && <p>{ru
            ? "Правки остались в этом окне. При смене проекта они пропадут."
            : "Your edits are still in this window. Switching projects will discard them."}</p>}
          {(!operator || canDraftProp === true) && (
            <button type="button" className="btn btn-secondary touch-target"
              disabled={saving || reloading} data-testid="form-editor-check-access"
              onClick={() => void loadEditorState(true, true, true)}>
              {reloading ? (ru ? "Проверяем доступ…" : "Checking access…")
                : (ru ? "Проверить доступ" : "Check access")}
            </button>
          )}
        </div>
      )}

      {/* Primary Load States */}
      {loadPhase === "LOADING" && (
        <LoadingState message={copy.loadingTitle} detail={copy.loadingDetail} />
      )}

      {loadPhase === "ERROR" && loadError && (
        <>
          {loadError.httpStatus === 403 ? (
            <div className="stack-sm" role="alert">
              <p>{ru ? "Редактор недоступен. Уточните доступ у администратора проекта."
                : "The editor is unavailable. Ask a project administrator for access."}</p>
              <button type="button" className="btn btn-secondary" onClick={() => void loadEditorState(false)}>
                {ru ? "Проверить доступ" : "Check access"}
              </button>
            </div>
          ) : loadError.offline ? (
            <OfflineLimitedBanner onRetry={() => void loadEditorState(false)} />
          ) : loadError.unknown ? (
            <UnknownOutcomeBanner
              correlationId={loadError.correlation_id}
              onCheckState={() => void loadEditorState(false)}
            />
          ) : (
            <ErrorState
              code={loadError.code}
              message={translateErrorCode(loadError.code, effectiveLocale)}
              detail={`${copy.serverCodeLabel}: ${loadError.code.toUpperCase()}`}
              correlationId={loadError.correlation_id}
              onRetry={() => void loadEditorState(false)}
            />
          )}
        </>
      )}

      {/* Save Feedback Banners */}
      {saveFeedback?.kind === "SUCCESS" && (
        <div
          className="card state-panel state-panel--ok stack-xs"
          data-testid="form-editor-save-success"
          role="status"
          aria-live="polite"
        >
          <p style={{ margin: 0, fontWeight: 700 }}>{saveFeedback.title}</p>
          {saveFeedback.detail && (
            <p className="text-sm" style={{ margin: 0 }}>
              {saveFeedback.detail}
            </p>
          )}
          {!operator && saveFeedback.correlationId && (
            <p className="mono-id" style={{ margin: 0 }}>
              {copy.correlationIdLabel}: {saveFeedback.correlationId}
            </p>
          )}
        </div>
      )}

      {saveFeedback?.kind === "CONFLICT" && (
        <div
          className="card state-panel state-panel--warn stack-sm"
          data-testid="form-editor-conflict-banner"
          role="alert"
        >
          <p style={{ margin: 0, fontWeight: 700 }}>{saveFeedback.title}</p>
          {saveFeedback.detail && (
            <p className="text-sm" style={{ margin: 0 }}>
              {saveFeedback.detail}
            </p>
          )}
          {!operator && saveFeedback.correlationId && (
            <p className="mono-id" style={{ margin: 0 }}>
              {copy.correlationIdLabel}: {saveFeedback.correlationId}
            </p>
          )}
          <div>
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="form-editor-reload-btn"
              disabled={reloading}
              onClick={() => {
                setSaveFeedback(null);
                void loadEditorState(false);
              }}
            >
              {copy.conflictReloadBtn}
            </button>
          </div>
        </div>
      )}

      {saveFeedback?.kind === "ERROR" && (
        <ErrorState
          testId="form-editor-save-error"
          code={saveFeedback.code}
          message={saveFeedback.title}
          detail={saveFeedback.detail}
          correlationId={saveFeedback.correlationId}
          retryable={false}
        />
      )}

      {saveFeedback?.kind === "OFFLINE" && (
        <OfflineLimitedBanner
          testId="form-editor-save-offline"
          onRetry={() => void loadEditorState(true)}
        />
      )}

      {saveFeedback?.kind === "UNKNOWN" && (
        <UnknownOutcomeBanner
          testId="form-editor-save-unknown"
          correlationId={saveFeedback.correlationId}
          onCheckState={() => void loadEditorState(true)}
        />
      )}

      {/* Structured Editor Form */}
      {loadPhase === "READY" && (
        <form
          onChange={() => {
            previewTrial(undefined);
            if (operator && saveFeedback?.kind === "SUCCESS") setSaveFeedback(null);
          }}
          className="stack-md"
          data-testid="form-editor-form"
          onSubmit={(ev) => void handleSaveSubmit(ev)}
          noValidate
        >
          {operator && <S4R6Step ru={ru} current={section + 1} total={sections.length} label={sections[section] ?? ""} />}
          {operator && <div ref={sectionButtons} className="ft-switch">
            {sections.map((label, index) => <button key={label} type="button"
              aria-pressed={section === index} onClick={() => selectSection(index)}>{label}</button>)}
          </div>}
          {/* Russian (RU) 4-section block */}
          <fieldset disabled={operator && !effectiveCanDraft} hidden={operator && section !== 0} className="card stack-sm" style={{ margin: 0 }}>
            <legend style={{ fontWeight: 700, padding: "0 4px" }}>{copy.ruSectionTitle}</legend>

            <div>
              <div className="row-between">
                <label className="field-label" htmlFor={ruHeadingFieldId}>
                  {copy.headingLabel}
                </label>
                <span className="text-xs text-muted">
                  {scalarLength(normalizeNfcTrim(ruParts.heading))} / {MAX_HEADING_SCALARS}
                </span>
              </div>
              <input
                {...invalidProps(ruHeadingFieldId)}
                id={ruHeadingFieldId}
                type="text"
                className="field-input"
                data-testid="form-editor-heading-ru"
                value={ruParts.heading}
                placeholder={copy.headingPlaceholderRu}
                disabled={saving}
                onChange={(ev) =>
                  setRuParts((prev) => ({ ...prev, heading: ev.target.value }))
                }
              />
              {hint(ruHeadingFieldId)}
            </div>

            <div>
              <div className="row-between">
                <label className="field-label" htmlFor={ruIntroFieldId}>
                  {copy.introLabel}
                </label>
                <span className="text-xs text-muted">
                  {scalarLength(normalizeNfcTrim(ruParts.intro))} / {MAX_INTRO_SCALARS}
                </span>
              </div>
              <textarea
                {...invalidProps(ruIntroFieldId)}
                id={ruIntroFieldId}
                rows={3}
                className="field-input"
                data-testid="form-editor-intro-ru"
                value={ruParts.intro}
                placeholder={copy.introPlaceholderRu}
                disabled={saving}
                onChange={(ev) =>
                  setRuParts((prev) => ({ ...prev, intro: ev.target.value }))
                }
              />
              {hint(ruIntroFieldId)}
            </div>

            <div>
              <div className="row-between">
                <label className="field-label" htmlFor={ruQuestionFieldId}>
                  {copy.questionLabel}
                </label>
                <span className="text-xs text-muted">
                  {scalarLength(normalizeNfcTrim(ruParts.question))} / {MAX_QUESTION_SCALARS}
                </span>
              </div>
              <input
                {...invalidProps(ruQuestionFieldId)}
                id={ruQuestionFieldId}
                type="text"
                className="field-input"
                data-testid="form-editor-question-ru"
                value={ruParts.question}
                placeholder={copy.questionPlaceholderRu}
                disabled={saving}
                onChange={(ev) =>
                  setRuParts((prev) => ({ ...prev, question: ev.target.value }))
                }
              />
              {hint(ruQuestionFieldId)}
            </div>

            <div>
              <label className="field-label" htmlFor={ruRulesFieldId}>
                {copy.rulesLabel}
              </label>
              <textarea
                {...invalidProps(ruRulesFieldId)}
                id={ruRulesFieldId}
                rows={4}
                className="field-input"
                data-testid="form-editor-rules-ru"
                value={ruParts.rules_body}
                placeholder={copy.rulesPlaceholderRu}
                disabled={saving}
                onChange={(ev) =>
                  setRuParts((prev) => ({ ...prev, rules_body: ev.target.value }))
                }
              />
              {hint(ruRulesFieldId)}
              <p className="text-xs text-muted" style={{ margin: "4px 0 0" }}>
                {copy.totalLengthLabel(ruTotalScalars, MAX_FORM_TEXT_SCALARS)}
              </p>
            </div>
          </fieldset>

          {/* English (EN) 4-section block */}
          <fieldset disabled={operator && !effectiveCanDraft} hidden={operator && section !== 1} className="card stack-sm" style={{ margin: 0 }}>
            <legend style={{ fontWeight: 700, padding: "0 4px" }}>{copy.enSectionTitle}</legend>

            <div>
              <div className="row-between">
                <label className="field-label" htmlFor={enHeadingFieldId}>
                  {copy.headingLabel}
                </label>
                <span className="text-xs text-muted">
                  {scalarLength(normalizeNfcTrim(enParts.heading))} / {MAX_HEADING_SCALARS}
                </span>
              </div>
              <input
                {...invalidProps(enHeadingFieldId)}
                id={enHeadingFieldId}
                type="text"
                className="field-input"
                data-testid="form-editor-heading-en"
                value={enParts.heading}
                placeholder={copy.headingPlaceholderEn}
                disabled={saving}
                onChange={(ev) =>
                  setEnParts((prev) => ({ ...prev, heading: ev.target.value }))
                }
              />
              {hint(enHeadingFieldId)}
            </div>

            <div>
              <div className="row-between">
                <label className="field-label" htmlFor={enIntroFieldId}>
                  {copy.introLabel}
                </label>
                <span className="text-xs text-muted">
                  {scalarLength(normalizeNfcTrim(enParts.intro))} / {MAX_INTRO_SCALARS}
                </span>
              </div>
              <textarea
                {...invalidProps(enIntroFieldId)}
                id={enIntroFieldId}
                rows={3}
                className="field-input"
                data-testid="form-editor-intro-en"
                value={enParts.intro}
                placeholder={copy.introPlaceholderEn}
                disabled={saving}
                onChange={(ev) =>
                  setEnParts((prev) => ({ ...prev, intro: ev.target.value }))
                }
              />
              {hint(enIntroFieldId)}
            </div>

            <div>
              <div className="row-between">
                <label className="field-label" htmlFor={enQuestionFieldId}>
                  {copy.questionLabel}
                </label>
                <span className="text-xs text-muted">
                  {scalarLength(normalizeNfcTrim(enParts.question))} / {MAX_QUESTION_SCALARS}
                </span>
              </div>
              <input
                {...invalidProps(enQuestionFieldId)}
                id={enQuestionFieldId}
                type="text"
                className="field-input"
                data-testid="form-editor-question-en"
                value={enParts.question}
                placeholder={copy.questionPlaceholderEn}
                disabled={saving}
                onChange={(ev) =>
                  setEnParts((prev) => ({ ...prev, question: ev.target.value }))
                }
              />
              {hint(enQuestionFieldId)}
            </div>

            <div>
              <label className="field-label" htmlFor={enRulesFieldId}>
                {copy.rulesLabel}
              </label>
              <textarea
                {...invalidProps(enRulesFieldId)}
                id={enRulesFieldId}
                rows={4}
                className="field-input"
                data-testid="form-editor-rules-en"
                value={enParts.rules_body}
                placeholder={copy.rulesPlaceholderEn}
                disabled={saving}
                onChange={(ev) =>
                  setEnParts((prev) => ({ ...prev, rules_body: ev.target.value }))
                }
              />
              {hint(enRulesFieldId)}
              <p className="text-xs text-muted" style={{ margin: "4px 0 0" }}>
                {copy.totalLengthLabel(enTotalScalars, MAX_FORM_TEXT_SCALARS)}
              </p>
            </div>
          </fieldset>

          {/* Ordered Source Choices (2..12) */}
          <fieldset disabled={operator && !effectiveCanDraft} hidden={operator && section !== 2} className="card stack-sm" style={{ margin: 0 }}>
            <div className="row-between">
              <legend style={{ fontWeight: 700, padding: "0 4px" }}>
                {copy.choicesSectionTitle} ({choices.length}/{MAX_CHOICES_COUNT})
              </legend>
              <button
                type="button"
                className="btn btn-secondary touch-target"
                {...invalidProps(headingId + "-add")}
                id={headingId + "-add"}
                data-testid="form-editor-add-choice"
                disabled={saving || choices.length >= MAX_CHOICES_COUNT}
                onClick={addChoice}
              >
                + {copy.addChoiceBtn}
              </button>
              {hint(headingId + "-add")}
            </div>

            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.choicesSectionHint}
            </p>

            {operator && <details className="r4-section">
              <summary>{ru ? "Готовые варианты на двух языках" : "Bilingual presets"}</summary>
              <p>{ru ? "Добавьте готовый вариант на двух языках или создайте свой. Ответ участника хранится отдельно от сведений о приглашении."
                : "Add a bilingual option or create your own. The answer is saved separately from invitation details."}</p>
              <div className="row-wrap">
                {sourceOptions.map(option => {
                  const included = choices.some(c => c.choice_id === option.choice_id ||
                    (option === sourceOptions[0] && c.choice_id === "ch-tg"));
                  return <button key={option.choice_id} type="button"
                    data-testid={`source-option-${option.choice_id}`}
                    disabled={saving || included || choices.length >= MAX_CHOICES_COUNT}
                    onClick={() => setChoices(prev => [...prev, {
                      ...option, key: option.choice_id, kind: "KNOWN", locked: false,
                    }])}>
                    {included ? "✓ " : "+ "}{ru ? option.ru : option.en}
                  </button>;
                })}
              </div>
            </details>}

            <div className="stack-sm">
              {choices.map((choice, idx) => (
                <div
                  key={choice.key}
                  className="stack-xs"
                  data-testid={`form-editor-choice-row-${idx}`}
                >
                  <button type="button" className="btn btn-secondary r4-secondary" aria-expanded={editingChoice === choice.key}
                    data-testid={`choice-edit-${idx}`}
                    style={{width:"100%", textAlign:"start", minHeight:44, overflowWrap:"anywhere"}}
                    onClick={() => editChoice(editingChoice === choice.key ? null : choice.key)}>
                    <strong>{idx + 1}. {(ru ? choice.ru : choice.en).trim() || choice.ru.trim() || choice.en.trim() ||
                      (ru ? "Новый вариант" : "New answer")}</strong>
                    {(!choice.ru.trim() || !choice.en.trim()) && <small className="r4-hint"> · {ru ? "Заполните" : "Missing"} {[
                      !choice.ru.trim() && "RU", !choice.en.trim() && "EN"].filter(Boolean).join(", ")}</small>}
                    {editingChoice === choice.key ? " ▴" : " ▾"}
                  </button>
                  {editingChoice === choice.key && <div className="r4-form stack-sm">
                    {choice.locked && <small>{copy.choiceLockedBadge}</small>}
                    <div className="row-wrap">
                      <button
                        type="button"
                        className="btn btn-secondary touch-target"
                        data-testid={`form-editor-choice-up-${idx}`}
                        disabled={saving || idx === 0}
                        onClick={() => moveChoice(idx, -1)}
                      >
                        ↑ {copy.moveUpBtn}
                      </button>
                      <button
                        type="button"
                        className="btn btn-secondary touch-target"
                        data-testid={`form-editor-choice-down-${idx}`}
                        disabled={saving || idx === choices.length - 1}
                        onClick={() => moveChoice(idx, 1)}
                      >
                        ↓ {copy.moveDownBtn}
                      </button>
                      <button
                        type="button"
                        className="btn btn-danger touch-target"
                        data-testid={`form-editor-choice-remove-${idx}`}
                        disabled={saving || choices.length <= MIN_CHOICES_COUNT}
                        onClick={() => {
                          if (window.confirm((ru ? "Удалить вариант из черновика? " : "Remove draft answer? ") +
                            (choice.ru || choice.en || String(idx + 1)))) removeChoice(idx);
                        }}
                      >
                        {copy.removeChoiceBtn}
                      </button>
                    </div>
                  <ChoiceOptions>
                    {operator && <summary>{ru ? "Код варианта" : "Answer code"}</summary>}
                    <label
                      className="field-label"
                      htmlFor={`choice-id-${choice.key}`}
                    >
                      {copy.choiceIdLabel}
                    </label>
                    <input
                      {...invalidProps(`choice-id-${choice.key}`)}
                      id={`choice-id-${choice.key}`}
                      type="text"
                      className="field-input"
                      data-testid={`form-editor-choice-id-${idx}`}
                      value={choice.choice_id}
                      disabled={saving || choice.locked}
                      onChange={(ev) => updateChoice(idx, { choice_id: ev.target.value })}
                    />
                    {hint(`choice-id-${choice.key}`)}
                  </ChoiceOptions>

                  <div>
                    <label
                      className="field-label"
                      htmlFor={`choice-kind-${choice.key}`}
                    >
                      {copy.choiceKindLabel}
                    </label>
                    <select
                      {...invalidProps(`choice-kind-${choice.key}`)}
                      id={`choice-kind-${choice.key}`}
                      className="field-select"
                      data-testid={`form-editor-choice-kind-${idx}`}
                      value={choice.kind}
                      disabled={saving || choice.locked}
                      onChange={(ev) =>
                        updateChoice(idx, { kind: ev.target.value as ChoiceKind })
                      }
                    >
                      {CHOICE_KINDS.map((kindOpt) => (
                        <option key={kindOpt} value={kindOpt}>
                          {copy.kindLabels[kindOpt]}
                        </option>
                      ))}
                    </select>
                    {hint(`choice-kind-${choice.key}`)}
                  </div>

                  <div>
                    <div className="row-between">
                      <label
                        className="field-label"
                        htmlFor={`choice-ru-${choice.key}`}
                      >
                        {copy.choiceRuLabel}
                      </label>
                      <span className="text-xs text-muted">
                        {scalarLength(normalizeNfcTrim(choice.ru))} / {MAX_CHOICE_LABEL_SCALARS}
                      </span>
                    </div>
                    <input
                      {...invalidProps(`choice-ru-${choice.key}`)}
                      id={`choice-ru-${choice.key}`}
                      type="text"
                      className="field-input"
                      data-testid={`form-editor-choice-ru-${idx}`}
                      value={choice.ru}
                      disabled={saving}
                      onChange={(ev) => updateChoice(idx, { ru: ev.target.value })}
                    />
                    {hint(`choice-ru-${choice.key}`)}
                  </div>

                  <div>
                    <div className="row-between">
                      <label
                        className="field-label"
                        htmlFor={`choice-en-${choice.key}`}
                      >
                        {copy.choiceEnLabel}
                      </label>
                      <span className="text-xs text-muted">
                        {scalarLength(normalizeNfcTrim(choice.en))} / {MAX_CHOICE_LABEL_SCALARS}
                      </span>
                    </div>
                    <input
                      {...invalidProps(`choice-en-${choice.key}`)}
                      id={`choice-en-${choice.key}`}
                      type="text"
                      className="field-input"
                      data-testid={`form-editor-choice-en-${idx}`}
                      value={choice.en}
                      disabled={saving}
                      onChange={(ev) => updateChoice(idx, { en: ev.target.value })}
                    />
                    {hint(`choice-en-${choice.key}`)}
                  </div>
                  <button type="button" className="r4-secondary" onClick={() => editChoice(null)}>
                    {ru ? "Готово" : "Done"}
                  </button>
                  </div>}
                </div>
              ))}
            </div>
          </fieldset>

          {/* Inline Validation Errors */}
          {!operator && combinedValidationMessages.length > 0 && (
            <div
              className="card state-panel state-panel--danger stack-xs"
              data-testid="form-editor-validation-errors"
              role="alert"
              aria-live="polite"
            >
              <p style={{ margin: 0, fontWeight: 700 }}>{copy.validationHeading}</p>
              <ul style={{ margin: 0, paddingLeft: "18px" }}>
                {combinedValidationMessages.map((msg, idx) => (
                  <li key={`${idx}-${msg}`} className="text-sm">
                    {msg}
                  </li>
                ))}
              </ul>
            </div>
          )}

          {operator && section > 0 && <button type="button" className="btn btn-secondary"
            onClick={() => { selectSection(section - 1); sectionButtons.current?.scrollIntoView({block:"center"}); }}>
            {ru ? "Назад" : "Back"} · {sections[section - 1]}</button>}
          {operator && section < 2 && <button type="button" className="btn btn-secondary"
            onClick={() => { selectSection(section + 1); sectionButtons.current?.scrollIntoView(); }}>{ru ? "Далее" : "Next"} · {sections[section + 1]}</button>}
          {/* Save Draft Action */}
          <div className="row-wrap">
            <button
              type="submit"
              className="btn btn-primary touch-target"
              data-testid="form-editor-save-btn"
              disabled={saving || reloading || !effectiveCanDraft}
            >
              {saving
                ? copy.savingBtn
                : hasExistingForm
                  ? copy.saveUpdateBtn
                  : copy.saveCreateBtn}
            </button>
          </div>
        </form>
      )}
      {operator && loadPhase === "READY" && canPreviewProp && effectiveCanDraft && !reloading && (
        <section className="s4-panel">
          <h3>{ru ? "Глазами участника" : "Participant preview"}</h3>
          <p>{ru ? "Один обязательный вопрос об источнике. Меняйте порядок вариантов во вкладке «Ответы». Публикация доступна отдельно в версиях." :
            "One required source question. Reorder choices under Answers. Publish separately from Versions."}</p>
          <div className="s4-controls">
            {(["ru","en"] as const).map(lang => <button className="btn btn-secondary" type="button"
              key={lang} aria-pressed={trial === lang} onClick={() => previewTrial(trial === lang ? undefined : lang)}>
              {ru ? "Просмотр" : "Preview"} · {lang === "ru" ? "Русский" : "English"}
            </button>)}
          </div>
          {trial && <S4DraftPreview key={trial + JSON.stringify(choices.map(c => c.key))}
            ru={trial === "ru"} parts={trial === "ru" ? ruParts : enParts} choices={choices} />}
        </section>
      )}
    </section>
  );
}

export default FormEditorPanel;
