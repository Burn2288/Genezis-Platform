/**
 * DEV-34 S3 Bilingual (RU / EN) Rule Editor, Dry-Run Preview & Version History Copy.
 *
 * Strictly zero Cyrillic characters in `RULE_EDITOR_COPY.en` and zero raw keys.
 */
import type { Locale } from "./index";

export interface RuleEditorCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly goModerationBtn: string;
  readonly loadingMessage: string;
  readonly forbiddenTitle: string;
  readonly forbiddenBody: string;
  readonly readOnlyNotice: string;
  readonly resourceLabel: string;
  readonly ruleSelectLabel: string;
  readonly newRuleOption: string;
  readonly editorModeLabel: string;
  readonly modeSimpleBtn: string;
  readonly modeAdvancedBtn: string;
  readonly saveDraftBtn: string;
  readonly savingDraftBtn: string;
  readonly createDraftBadge: string;
  readonly updateDraftBadge: string;
  readonly states: {
    readonly DRAFT: string;
    readonly PUBLISHED: string;
    readonly DISABLED: string;
  };
  readonly evaluations: {
    readonly NOT_EVALUATED: string;
    readonly MATCH: string;
    readonly NO_MATCH: string;
    readonly STOPPED: string;
  };
  readonly feedback: {
    readonly draftSavedPrefix: string;
    readonly previewCompletedPrefix: string;
    readonly publishedPrefix: string;
    readonly rolledBackPrefix: string;
    readonly disabledPrefix: string;
    readonly stepUpMinted: string;
    readonly jsonApplied: string;
    readonly jsonFormatted: string;
  };
  readonly errors: {
    readonly offlineReadOnly: string;
    readonly invalidJsonSyntax: string;
    readonly invalidRuleShape: string;
    readonly invalidRuleSpec: string;
    readonly stepUpRequired: string;
    readonly stepUpExpired: string;
    readonly stepUpConsumed: string;
    readonly versionConflict: string;
    readonly invalidState: string;
    readonly forbiddenAction: string;
    readonly genericActionError: string;
  };
  readonly announcements: {
    readonly loadedPrefix: string;
    readonly draftSaved: string;
    readonly previewCompleted: string;
    readonly published: string;
    readonly rolledBack: string;
    readonly disabled: string;
  };
}

export const RULE_EDITOR_COPY: Record<Locale, RuleEditorCopy> = {
  ru: {
    title: "Редактор правил и предпросмотр",
    subtitle:
      "Единый канонический RuleSpec v2 в простом и расширенном JSON-режимах, безопасный dry-run предпросмотр без побочных эффектов, публикация, откат и отключение с Step-Up.",
    refreshBtn: "Обновить",
    goModerationBtn: "Модерация",
    loadingMessage: "Загружаем правила, тестовые события и историю версий…",
    forbiddenTitle: "Доступ к редактору правил запрещён",
    forbiddenBody:
      "У текущей роли нет права просмотра или редактирования правил в этом проекте.",
    readOnlyNotice:
      "Режим просмотра и предпросмотра: сохранение черновиков, публикация, откат и отключение требуют повышенных прав.",
    resourceLabel: "Пространство правил",
    ruleSelectLabel: "Выбор правила",
    newRuleOption: "+ Создать новое правило (черновик)",
    editorModeLabel: "Режим редактирования",
    modeSimpleBtn: "Простой режим",
    modeAdvancedBtn: "Расширенный JSON",
    saveDraftBtn: "Сохранить черновик",
    savingDraftBtn: "Сохраняем…",
    createDraftBadge: "Новый черновик (CREATE)",
    updateDraftBadge: "Обновление правила (UPDATE)",
    states: {
      DRAFT: "Черновик (DRAFT)",
      PUBLISHED: "Опубликовано (PUBLISHED)",
      DISABLED: "Отключено (DISABLED)",
    },
    evaluations: {
      NOT_EVALUATED: "Не оценивалось (NOT_EVALUATED)",
      MATCH: "Сработало (MATCH)",
      NO_MATCH: "Не сработало (NO_MATCH)",
      STOPPED: "Остановлено по лимиту (STOPPED)",
    },
    feedback: {
      draftSavedPrefix: "Черновик правила сохранён, версия:",
      previewCompletedPrefix: "Dry-run предпросмотр завершён без побочных эффектов:",
      publishedPrefix: "Правило опубликовано, новая версия:",
      rolledBackPrefix: "Откат выполнен, создана новая опубликованная версия:",
      disabledPrefix: "Правило отключено, новая версия:",
      stepUpMinted: "Одноразовый Step-Up proof получен и подставлен в поле подтверждения.",
      jsonApplied: "JSON применён к каноническому черновику RuleSpec.",
      jsonFormatted: "JSON отформатирован.",
    },
    errors: {
      offlineReadOnly:
        "Автономный режим: сохранение черновиков, публикация, откат и отключение заблокированы.",
      invalidJsonSyntax: "Ошибка синтаксиса JSON. Исправьте JSON перед применением или сменой режима.",
      invalidRuleShape:
        "Объект JSON должен содержать ruleId, trigger, predicate (с полем op), actions (массив) и limitsVersion: 2.",
      invalidRuleSpec:
        "Сервер отклонил RuleSpec (400 INVALID_RULE_SPEC): проверьте синтаксис, совместимость полей или регулярное выражение.",
      stepUpRequired:
        "Для публикации, отката и отключения правила требуется свежий одноразовый Step-Up proof.",
      stepUpExpired:
        "Срок действия Step-Up proof истёк. Получите новый proof и повторите.",
      stepUpConsumed:
        "Этот Step-Up proof уже использован. Получите новый одноразовый proof.",
      versionConflict:
        "Конфликт версий правила (VERSION_CONFLICT). Загружена актуальная версия с сервера.",
      invalidState:
        "Переход недопустим в текущем состоянии правила (проверьте, сохранён ли свежий черновик или выбрана историческая опубликованная версия).",
      forbiddenAction: "У текущей роли нет права выполнять это действие с правилами (403).",
      genericActionError: "Не удалось выполнить операцию редактора правил. Проверьте данные и права.",
    },
    announcements: {
      loadedPrefix: "Редактор правил обновлён. Правил:",
      draftSaved: "Черновик правила сохранён.",
      previewCompleted: "Предпросмотр правила завершён.",
      published: "Правило опубликовано.",
      rolledBack: "Откат правила выполнен.",
      disabled: "Правило отключено.",
    },
  },
  en: {
    title: "Rule Editor & Dry-Run Preview",
    subtitle:
      "Single canonical RuleSpec v2 across Simple and Advanced JSON modes, zero-side-effect dry-run preview, and Step-Up guarded publish, rollback, and disable.",
    refreshBtn: "Refresh",
    goModerationBtn: "Moderation",
    loadingMessage: "Loading rules, sample events, and immutable version history…",
    forbiddenTitle: "Access to rule editor denied",
    forbiddenBody:
      "Your current role does not hold permission to view or edit rules in this project.",
    readOnlyNotice:
      "Preview-only mode: saving drafts, publishing, rolling back, and disabling rules require elevated permissions.",
    resourceLabel: "Rule space",
    ruleSelectLabel: "Select rule",
    newRuleOption: "+ Create new rule (draft)",
    editorModeLabel: "Editor mode",
    modeSimpleBtn: "Simple mode",
    modeAdvancedBtn: "Advanced JSON",
    saveDraftBtn: "Save draft",
    savingDraftBtn: "Saving…",
    createDraftBadge: "New draft (CREATE)",
    updateDraftBadge: "Update rule (UPDATE)",
    states: {
      DRAFT: "Draft (DRAFT)",
      PUBLISHED: "Published (PUBLISHED)",
      DISABLED: "Disabled (DISABLED)",
    },
    evaluations: {
      NOT_EVALUATED: "Not evaluated (NOT_EVALUATED)",
      MATCH: "Matched (MATCH)",
      NO_MATCH: "No match (NO_MATCH)",
      STOPPED: "Stopped by budget (STOPPED)",
    },
    feedback: {
      draftSavedPrefix: "Rule draft saved, version:",
      previewCompletedPrefix: "Dry-run preview completed with zero side effects:",
      publishedPrefix: "Rule published, new version:",
      rolledBackPrefix: "Rollback completed, created new published version:",
      disabledPrefix: "Rule disabled, new version:",
      stepUpMinted: "Single-use Step-Up proof obtained and filled into the confirmation field.",
      jsonApplied: "JSON applied to the canonical RuleSpec draft.",
      jsonFormatted: "JSON formatted.",
    },
    errors: {
      offlineReadOnly:
        "Offline mode: saving drafts, publishing, rolling back, and disabling rules are disabled.",
      invalidJsonSyntax: "Invalid JSON syntax. Fix the JSON before applying or switching modes.",
      invalidRuleShape:
        "JSON object must contain ruleId, trigger, predicate (with op), actions (array), and limitsVersion: 2.",
      invalidRuleSpec:
        "Server rejected RuleSpec (400 INVALID_RULE_SPEC): verify syntax, trigger/field compatibility, or regex pattern.",
      stepUpRequired:
        "A fresh single-use Step-Up proof is required to publish, roll back, or disable a rule.",
      stepUpExpired:
        "The Step-Up proof has expired. Obtain a fresh proof and retry.",
      stepUpConsumed:
        "This Step-Up proof has already been consumed. Obtain a new single-use proof.",
      versionConflict:
        "Rule version conflict (VERSION_CONFLICT). Reloaded the latest server version.",
      invalidState:
        "Transition is not allowed in the current rule state (verify a fresh draft exists or a prior published version is selected).",
      forbiddenAction: "Your current role is not permitted to perform this rule action (403).",
      genericActionError: "Rule editor action failed. Check inputs and permissions, then retry.",
    },
    announcements: {
      loadedPrefix: "Rule editor updated. Rules:",
      draftSaved: "Rule draft saved.",
      previewCompleted: "Rule preview completed.",
      published: "Rule published.",
      rolledBack: "Rule rolled back.",
      disabled: "Rule disabled.",
    },
  },
};

export function formatRuleStateLabel(state: string, copy: RuleEditorCopy): string {
  switch (state) {
    case "DRAFT":
      return copy.states.DRAFT;
    case "PUBLISHED":
      return copy.states.PUBLISHED;
    case "DISABLED":
      return copy.states.DISABLED;
    default:
      return state;
  }
}

export function formatEvaluationLabel(
  evaluation: string,
  copy: RuleEditorCopy,
): string {
  switch (evaluation) {
    case "NOT_EVALUATED":
      return copy.evaluations.NOT_EVALUATED;
    case "MATCH":
      return copy.evaluations.MATCH;
    case "NO_MATCH":
      return copy.evaluations.NO_MATCH;
    case "STOPPED":
      return copy.evaluations.STOPPED;
    default:
      return evaluation;
  }
}
