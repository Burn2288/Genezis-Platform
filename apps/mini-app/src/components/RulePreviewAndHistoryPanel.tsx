import { RuleSentence } from "./RuleSimpleEditorPanel";
import { useEffect, useMemo, useState } from "react";
import type {
  RuleAuditWire,
  RuleDetailWire,
  RuleSampleEventWire,
} from "../api/ruleEditor";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export type RuleSection = "check" | "history" | "manage" | "diagnostics" | "manual";

export interface RulePreviewAndHistoryPanelProps {
  section?: RuleSection;
  locale: "ru" | "en";
  activeRule: RuleDetailWire | null;
  draftVersion: number;
  onPreviewVersion?: (version: number) => void;
  sampleEvents: readonly RuleSampleEventWire[];
  selectedSampleIds: readonly string[];
  previewOutcome: {
    rule_id: string;
    version: number;
    state: string;
    evaluation: string;
  } | null;
  durableQuotaUsed: number;
  effectsEmittedCount: number;
  auditLog: readonly RuleAuditWire[];
  canPreview: boolean;
  personal?: boolean;
  canPublish: boolean;
  canRollback: boolean;
  rollbackTargets?: RuleDetailWire["versions"];
  onCorrect?: (kind: string) => void;
  canDisable: boolean;
  busy: boolean;
  stepUpProofId: string;
  onChangeStepUpProofId: (val: string) => void;
  onMintStepUpProof: (
    commandId:
      | "CR-09.rule.publish.v1"
      | "CR-09.rule.rollback.v1"
      | "CR-09.rule.disable.v1",
    targetVersion?: number,
  ) => Promise<void> | void;
  onToggleSampleId: (id: string) => void;
  onRunPreview: () => Promise<void> | void;
  onPublish: (proofId: string) => Promise<void> | void;
  onRollback: (targetVersion: number, proofId: string) => Promise<void> | void;
  onDisable: (proofId: string) => Promise<void> | void;
}

type StepUpCommandId =
  | "CR-09.rule.publish.v1"
  | "CR-09.rule.rollback.v1"
  | "CR-09.rule.disable.v1";

interface PreviewHistoryCopy {
  readonly previewHeading: string;
  readonly previewSubtitle: string;
  readonly samplesHeading: string;
  readonly noSamples: string;
  readonly runPreviewBtn: string;
  readonly runningPreviewBtn: string;
  readonly previewResultLabel: string;
  readonly notEvaluatedYet: string;
  readonly quotaUsedLabel: string;
  readonly effectsEmittedLabel: string;
  readonly zeroSideEffectsNote: string;
  readonly lifecycleHeading: string;
  readonly stepUpIntentLabel: string;
  readonly intentPublish: string;
  readonly intentRollback: string;
  readonly intentDisable: string;
  readonly stepUpProofLabel: string;
  readonly stepUpProofPlaceholder: string;
  readonly mintProofBtn: string;
  readonly publishBtn: string;
  readonly disableBtn: string;
  readonly noActiveRule: string;
  readonly historyHeading: string;
  readonly historyEmpty: string;
  readonly rollbackBtn: string;
  readonly rolledBackFromPrefix: string;
  readonly updatedByLabel: string;
  readonly savedAtLabel: string;
  readonly auditHeading: string;
  readonly auditEmpty: string;
}

const COPY: Record<"ru" | "en", PreviewHistoryCopy> = {
  ru: {
    previewHeading: "Проверка правила",
    previewSubtitle: "Выберите примеры для проверки этой версии.",
    samplesHeading: "Тестовые события для проверки",
    noSamples: "Для выбранного ресурса нет тестовых событий.",
    runPreviewBtn: "Проверить правило",
    runningPreviewBtn: "Проверка…",
    previewResultLabel: "Результат проверки",
    notEvaluatedYet: "Ещё не проверено",
    quotaUsedLabel: "Расход квоты",
    effectsEmittedLabel: "Отправлено действий",
    zeroSideEffectsNote: "Проверка не расходует квоту и не запускает действия.",
    lifecycleHeading: "Управление правилом",
    stepUpIntentLabel: "Действие для подтверждения",
    intentPublish: "Опубликовать",
    intentRollback: "Вернуть версию",
    intentDisable: "Отключить",
    stepUpProofLabel: "Код подтверждения",
    stepUpProofPlaceholder: "Введите одноразовый код",
    mintProofBtn: "Получить код подтверждения",
    publishBtn: "Опубликовать версию",
    disableBtn: "Отключить правило",
    noActiveRule: "Выберите правило.",
    historyHeading: "История версий правила",
    historyEmpty: "Версии правила отсутствуют.",
    rollbackBtn: "Откатиться к v",
    rolledBackFromPrefix: "Откат с v",
    updatedByLabel: "Автор",
    savedAtLabel: "Сохранено (местное время)",
    auditHeading: "Журнал аудита правил",
    auditEmpty: "Записей аудита правил пока нет.",
  },
  en: {
    previewHeading: "Rule preview",
    previewSubtitle: "Choose examples to test this version.",
    samplesHeading: "Sample events for preview",
    noSamples: "No sample events available for the selected resource.",
    runPreviewBtn: "Test rule",
    runningPreviewBtn: "Evaluating…",
    previewResultLabel: "Evaluation result",
    notEvaluatedYet: "Not tested yet",
    quotaUsedLabel: "Quota used",
    effectsEmittedLabel: "Actions sent",
    zeroSideEffectsNote: "Testing uses no quota and triggers no actions.",
    lifecycleHeading: "Manage rule",
    stepUpIntentLabel: "Action to confirm",
    intentPublish: "Publish",
    intentRollback: "Restore version",
    intentDisable: "Disable",
    stepUpProofLabel: "Confirmation code",
    stepUpProofPlaceholder: "Enter a single-use code",
    mintProofBtn: "Get confirmation code",
    publishBtn: "Publish version",
    disableBtn: "Disable rule",
    noActiveRule: "Select a rule.",
    historyHeading: "Rule Version History",
    historyEmpty: "No saved rule versions yet.",
    rollbackBtn: "Rollback to v",
    rolledBackFromPrefix: "Rolled back from v",
    updatedByLabel: "Updated by",
    savedAtLabel: "Saved at (local time)",
    auditHeading: "Rule Editor Audit Log",
    auditEmpty: "No rule audit entries yet.",
  },
};

const terms: Record<string, [string, string]> = {
  MATCH: ["Условие выполнено", "Condition met"],
  NO_MATCH: ["Условие не выполнено", "Condition not met"],
  NOT_EVALUATED: ["Ещё не проверено", "Not tested yet"],
  STOPPED: ["Проверка остановлена", "Test stopped"],
  DRAFT: ["Черновик", "Draft"],
  DISABLED: ["Отключено", "Disabled"],
  PUBLISHED: ["Опубликовано", "Published"],
  MODERATION_FACT: ["Событие модерации", "Moderation event"],
  MESSAGE: ["Сообщение", "Message"],
  JOIN_OBSERVED: ["Вступление в группу", "Group join"],
  "sample-link": ["Сообщение со ссылкой example.invalid", "Message with an example.invalid link"],
  "sample-join": ["Вступление нового участника", "New member joins"],
  "sample-flood-suppressed": ["Поток сообщений без уведомления", "Message flood without notification"],
  GROUP_MESSAGE_BURST: ["Поток сообщений за 10 секунд во всей группе", "Group messages over 10 seconds"],
  TELEGRAM_MEMBERSHIP_PRESENT: ["Участник в группе", "Member present"],
  TELEGRAM_MEMBERSHIP_ABSENT: ["Участника нет в группе", "Member absent"],
  "sample-flood": ["Поток сообщений", "Message flood"],
  "CR-09.rule.preview.v1": ["Проверка правила", "Rule preview"],
  "CR-09.rule.publish.v1": ["Публикация", "Publication"],
  "CR-09.rule.disable.v1": ["Отключение", "Disable rule"],
  "CR-09.rule.rollback.v1": ["Возврат версии", "Restore version"],
  "CR-09.rule.draft.save.v1": ["Сохранение черновика", "Save draft"],
  PREVIEW: ["Проверка", "Preview"],
};

function technical(ru: boolean, values: unknown) {
  return <details className="text-xs" style={{ minWidth: 0, maxWidth: "100%" }}>
    <summary>{ru ? "Технические подробности" : "Technical details"}</summary>
    <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{JSON.stringify(values, null, 2)}</pre>
  </details>;
}

function ruleStateTone(state: string): { tone: StatusTone; icon: string } {
  switch (state.toUpperCase()) {
    case "PUBLISHED":
      return { tone: "ok", icon: "✓" };
    case "DRAFT":
      return { tone: "info", icon: "…" };
    case "DISABLED":
      return { tone: "danger", icon: "×" };
    default:
      return { tone: "neutral", icon: "•" };
  }
}

function evaluationTone(evaluation: string): { tone: StatusTone; icon: string } {
  switch (evaluation.toUpperCase()) {
    case "MATCH":
      return { tone: "ok", icon: "✓" };
    case "NO_MATCH":
      return { tone: "info", icon: "i" };
    case "STOPPED":
      return { tone: "danger", icon: "×" };
    case "NOT_EVALUATED":
    default:
      return { tone: "neutral", icon: "•" };
  }
}

export function RulePreviewAndHistoryPanel({
  locale,
  section,
  activeRule,
  draftVersion,
  onPreviewVersion,
  sampleEvents,
  selectedSampleIds,
  previewOutcome,
  durableQuotaUsed,
  effectsEmittedCount,
  auditLog,
  canPreview,
  personal,
  canPublish,
  canRollback,
  rollbackTargets,
  onCorrect,
  canDisable,
  busy,
  stepUpProofId,
  onChangeStepUpProofId,
  onMintStepUpProof,
  onToggleSampleId,
  onRunPreview,
  onPublish,
  onRollback,
  onDisable,
}: RulePreviewAndHistoryPanelProps) {
  const copy = COPY[locale];


  const [requestedIntent, setStepUpIntent] = useState<StepUpCommandId>("CR-09.rule.publish.v1");

  const intents: StepUpCommandId[] = [];
  if (canPublish) intents.push("CR-09.rule.publish.v1");
  if (canRollback) intents.push("CR-09.rule.rollback.v1");
  if (canDisable) intents.push("CR-09.rule.disable.v1");
  const stepUpIntent = intents.includes(requestedIntent) ? requestedIntent : intents[0];

  const selectedSet = useMemo(() => new Set(selectedSampleIds), [selectedSampleIds]);

  const sortedVersions = useMemo(() => {
    if (!activeRule) {
      return [];
    }
    return [...activeRule.versions].sort((a, b) => b.version - a.version);
  }, [activeRule]);

  const previewSpec = previewOutcome && activeRule?.rule_id === previewOutcome.rule_id
    ? sortedVersions.find(v => v.version === previewOutcome.version)?.spec
    : undefined;
  const sample = selectedSampleIds.length === 1
    ? sampleEvents.find(event => event.id === selectedSampleIds[0])
    : undefined;
  const ru = locale === "ru";
  const term = (key: string, fallback = ru ? "Нет данных" : "Unavailable") =>
    Object.hasOwn(terms, key) ? terms[key][ru ? 0 : 1] : fallback;
  const eventName = (ev: RuleSampleEventWire) => term(ev.fact_kind || "", term(ev.id,
    term(ev.trigger, ru ? "Тестовое событие" : "Sample event")));
  const versionText = ru ? "Версия" : "Version";
  const warningResult = !previewSpec || !sample ? null
    : !previewSpec.actions.some(action => action.type === "warn")
      ? (ru ? "В этой версии нет предупреждения." : "This version has no warning.")
    : previewOutcome?.evaluation === "NO_MATCH"
      ? (ru ? "Условие не совпало. Предупреждение не выбрано." : "No match. Warning not selected.")
    : previewOutcome?.evaluation !== "MATCH"
      ? (ru ? "Проверка предупреждения не завершена." : "Warning check incomplete.")
    : sample.notification_eligible === false
      ? (ru ? "Правило совпало, хотя пример не допускает уведомление. Проверьте условие разрешения."
            : "The rule matched an ineligible sample. Check the eligibility condition.")
      : (ru ? "Правило совпало. Предупреждение есть в действиях. Допуск к отправке не проверялся."
            : "Rule matched and includes a warning. Dispatch eligibility was not checked.");

  const [restore, selectRestore] = useState(0);
  const target = rollbackTargets?.find(v => v.version === restore);
  const restoring = personal && stepUpIntent === "CR-09.rule.rollback.v1";
  useEffect(() => selectRestore(0), [activeRule, stepUpIntent]);
  const hasProof = stepUpProofId.trim().length > 0;
  const [confirmed, setConfirmed] = useState(false);
  useEffect(() => setConfirmed(false), [activeRule, stepUpIntent, stepUpProofId, restore]);
  const needsConfirmation = personal && stepUpIntent === "CR-09.rule.disable.v1";
  const evalStr = previewOutcome?.evaluation ?? "NOT_EVALUATED";
  const evalBadgeStyle = evaluationTone(evalStr);
  const evalBadgeLabel = previewOutcome ? term(evalStr) : copy.notEvaluatedYet;

  const counters = (
        <div
          data-testid="preview-side-effect-counters"
          className="text-xs"
          style={{ overflowWrap: "anywhere" }}
        >
          <strong>{copy.quotaUsedLabel}:</strong> {durableQuotaUsed} ·{" "}
          <strong>{copy.effectsEmittedLabel}:</strong> {effectsEmittedCount}
        </div>
  );
  return (
    <section
      className="card rules-card stack-sm"
      data-testid="rule-preview-panel"
      aria-label={section === "manage" ? copy.lifecycleHeading : section === "diagnostics"
        ? copy.auditHeading : section === "history" ? copy.historyHeading : copy.previewHeading}
      style={{
        minWidth: 0,
        maxWidth: "100%",
        boxSizing: "border-box",
        overflowWrap: "anywhere",
      }}
    >
      {(!section || section === "check") && <>
      {/* 1. Dry-Run Preview */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, fontSize: "1.0625rem" }}>
          {copy.previewHeading} (v{draftVersion})
        </h2>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.previewSubtitle}
        </p>
      </div>

      <div className="stack-xs" style={{ minWidth: 0 }}>
        {personal && activeRule && <label className="field-group stack-xs">
          {locale === "ru" ? "Версия только для предпросмотра" : "Version for preview only"}
          <select className="select" style={{ width: "100%", minWidth: 0 }} data-testid="preview-version" disabled={busy} value={draftVersion}
            onChange={event => onPreviewVersion?.(Number(event.target.value))}>
            {sortedVersions.map(v => <option key={v.version} value={v.version}>
              v{v.version} · {term(v.state)} · {term(v.spec.trigger, ru ? "Событие" : "Event")}
            </option>)}
          </select>
        </label>}
        <strong className="text-sm">{copy.samplesHeading}</strong>
        {sampleEvents.length === 0 ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.noSamples}
          </p>
        ) : (
          <div className="stack-xs" style={{ minWidth: 0 }}>
            {sampleEvents.map((ev, index) => (
              <div key={ev.id} style={{ minWidth: 0 }}>
                <label
                  className="card-subtle touch-target"
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "10px",
                    minHeight: "44px",
                    minWidth: 0,
                    maxWidth: "100%",
                    boxSizing: "border-box",
                    cursor: busy ? "not-allowed" : "pointer",
                  }}
                >
                  <input
                    type={personal ? "radio" : "checkbox"}
                    name={personal ? "rule-preview-event" : undefined}
                    data-testid={`preview-sample-checkbox-${ev.id}`}
                    checked={selectedSet.has(ev.id)}
                    disabled={busy}
                    onChange={() => onToggleSampleId(ev.id)}
                    style={{ width: "20px", height: "20px", flexShrink: 0 }}
                  />
                  <span className="text-xs" style={{ minWidth: 0, overflowWrap: "anywhere" }}>
                    <strong>{index + 1}. {eventName(ev)}</strong>
                    {personal && ev.fact_count != null && ` · ${ru ? "Количество" : "Count"}: ${ev.fact_count}`}
                    {personal && ev.notification_eligible != null && (
                      ev.notification_eligible
                        ? (ru ? " · предварительно разрешено уведомить" : " · provisionally eligible")
                        : (ru ? " · уведомление подавлено" : " · notification suppressed")
                    )}
                    {personal && ev.is_newcomer != null && (ev.is_newcomer
                      ? (ru ? " · новичок" : " · newcomer") : (ru ? " · не новичок" : " · existing member"))}
                  </span>
                </label>
              {technical(ru, { id: ev.id, trigger: ev.trigger, event_text: ev.event_text,
                fact_kind: ev.fact_kind, ...(personal && { "fact.count": ev.fact_count,
                  "subject.isNewcomer": ev.is_newcomer, notification_eligible: ev.notification_eligible }) })}
              </div>
            ))}
          </div>
        )}
      </div>

      <button
        type="button"
        className={section ? "btn btn-primary r4-primary touch-target" : "btn btn-secondary touch-target"}
        data-testid="rule-preview-run-btn"
        disabled={!canPreview || busy || !activeRule}
        onClick={() => void onRunPreview()}
        style={{
          minHeight: "44px",
          width: "100%",
          maxWidth: "100%",
          boxSizing: "border-box",
        }}
      >
        {busy ? copy.runningPreviewBtn : copy.runPreviewBtn}
      </button>

      {/* Preview Result & Side-Effect Counters */}
      <div
        className="card-subtle rules-card stack-xs"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
            minWidth: 0,
          }}
        >
          {personal && previewOutcome && <strong data-testid="preview-event-result">
            {versionText} {previewOutcome.version}{sample && ` · ${eventName(sample)}`}
          </strong>}
          {personal && warningResult && <p role="status" data-testid="preview-warning">
            {warningResult}
            {locale === "ru" ? " Предпросмотр ничего не отправляет." : " Preview sends nothing."}
          </p>}
          <span className="text-xs text-muted">{copy.previewResultLabel}</span>
          <StatusBadge
            tone={evalBadgeStyle.tone}
            icon={evalBadgeStyle.icon}
            label={evalBadgeLabel}
            testId="preview-result-badge"
            role="status"
          />
        </div>

        {previewOutcome && technical(ru, { ...previewOutcome, samples: selectedSampleIds })}
        {!section && counters}

        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.zeroSideEffectsNote}
        </p>
      </div>
      </>}

      {(!section || section === "history") && personal && activeRule && <RuleMatches key={activeRule.rule_id} rule={activeRule} ru={locale === "ru"} onCorrect={busy ? undefined : onCorrect} />}

      {(!section || section === "manage") && <>
      {/* 2. Step-Up & Lifecycle Actions */}
      <div
        className="card-subtle rules-card stack-sm"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <strong className="text-sm">{copy.lifecycleHeading}</strong>

        {(canPublish || canRollback || canDisable) && (
          <>
            <label className="field-group stack-xs" htmlFor="rule-stepup-intent-field">
              <span className="text-xs" style={{ fontWeight: 600 }}>
                {copy.stepUpIntentLabel}
              </span>
              <select
                id="rule-stepup-intent-field"
                className="select"
                data-testid="rule-stepup-intent-select"
                value={stepUpIntent}
                onChange={(ev) => {
                  onChangeStepUpProofId("");
                  setStepUpIntent(ev.target.value as StepUpCommandId);
                }}
                disabled={busy}
                style={{
                  width: "100%",
                  maxWidth: "100%",
                  minWidth: 0,
                  minHeight: "44px",
                  boxSizing: "border-box",
                }}
              >
                {canPublish && <option value="CR-09.rule.publish.v1">{copy.intentPublish}</option>}
                {canRollback && <option value="CR-09.rule.rollback.v1">{copy.intentRollback}</option>}
                {canDisable && <option value="CR-09.rule.disable.v1">{copy.intentDisable}</option>}
              </select>
            </label>

            {restoring && activeRule && <div className="stack-xs" data-testid="rollback-impact">
              <label>{locale === "ru" ? "Восстановить опубликованную версию" : "Restore published version"}
                <select className="select" data-testid="rollback-source" disabled={busy} value={target?.version ?? 0}
                  onChange={e => { onChangeStepUpProofId(""); selectRestore(Number(e.target.value)); }}>
                  <option value={0}>{locale === "ru" ? "Выберите версию" : "Select version"}</option>
                  {rollbackTargets?.map(v => <option key={v.version} value={v.version}>v{v.version} · {new Date(v.saved_at).toLocaleString(ru ? "ru-RU" : "en")}</option>)}
                </select>
              </label>
              {target && <>
                <p>{locale === "ru"
                  ? `Версия v${target.version} будет опубликована как v${activeRule.current_version + 1}. Правило станет активным. История сохранится.`
                  : `Version v${target.version} will be published as v${activeRule.current_version + 1}. The rule will be active. History is retained.`}</p>
                {technical(ru, target.spec)}
                {hasProof && <label><input type="checkbox" disabled={busy} checked={confirmed}
                  data-testid="confirm-rollback" onChange={e => setConfirmed(e.target.checked)} />
                  {locale === "ru" ? " Подтверждаю повторную публикацию" : " Confirm republication"}</label>}
              </>}
            </div>}
            {needsConfirmation && activeRule && <div className="stack-xs" data-testid="disable-impact">
              <p>{locale === "ru"
                ? `Отключение создаст версию v${activeRule.current_version + 1}. История сохранится. Уже выполненные действия останутся в силе.`
                : `Disabling creates v${activeRule.current_version + 1}. History is retained. Completed actions remain in effect.`}</p>
              {activeRule.published_version != null && <strong>{locale === "ru"
                ? "Будет снята с публикации версия " : "Version to unpublish "}v{activeRule.published_version}</strong>}
              {hasProof && <label>
                <input type="checkbox" disabled={busy} checked={confirmed} data-testid="confirm-disable"
                  onChange={e => setConfirmed(e.target.checked)} />
                {ru ? " Подтверждаю отключение выбранного правила" : " Confirm disabling the selected rule"}
              </label>}
            </div>}
            {personal && activeRule && technical(ru, { rule_id: activeRule.rule_id, command: stepUpIntent })}
            {personal ? <p className="text-xs" role="status" style={{ overflowWrap: "anywhere" }}>
              {versionText} {activeRule?.current_version} · {hasProof
                ? (locale === "ru" ? "Проверьте действие. Кнопка ниже подпишет запрос устройством." : "Review the action. The button below signs the request with this device.")
                : (locale === "ru" ? "Сначала подготовьте запрос для подписи." : "Prepare the request for signing first.")}
            </p> : <label className="field-group stack-xs" htmlFor="rule-stepup-proof-field">
              <span className="text-xs" style={{ fontWeight: 600 }}>
                {copy.stepUpProofLabel}
              </span>
              <input
                id="rule-stepup-proof-field"
                type="text"
                className="input"
                data-testid="rule-stepup-proof-input"
                value={stepUpProofId}
                onChange={(ev) => onChangeStepUpProofId(ev.target.value)}
                placeholder={copy.stepUpProofPlaceholder}
                disabled={busy}
                style={{
                  width: "100%",
                  maxWidth: "100%",
                  minWidth: 0,
                  minHeight: "44px",
                  boxSizing: "border-box",
                }}
              />
            </label>}

            {(!section || !hasProof) && <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="rule-stepup-proof-btn"
              disabled={busy || !activeRule || (restoring && !target)}
              onClick={() => void onMintStepUpProof(stepUpIntent, restoring ? target?.version : undefined)}
              style={{
                minHeight: "44px",
                width: "100%",
                maxWidth: "100%",
                boxSizing: "border-box",
              }}
            >
              {personal ? (locale === "ru" ? "Подготовить подпись" : "Prepare signature") : copy.mintProofBtn}
            </button>}
          </>
        )}

        <div
          className="row-wrap"
          style={{ display: "flex", flexWrap: "wrap", gap: "8px", minWidth: 0 }}
        >
          {canPublish && (!section || stepUpIntent === "CR-09.rule.publish.v1") && (
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="rule-publish-btn"
              disabled={busy || !activeRule || !hasProof || stepUpIntent !== "CR-09.rule.publish.v1"}
              onClick={() => void onPublish(stepUpProofId.trim())}
              style={{
                minHeight: "44px",
                flex: "1 1 140px",
                maxWidth: "100%",
                boxSizing: "border-box",
              }}
            >
              {copy.publishBtn}
            </button>
          )}
          {restoring && target && activeRule && <button type="button" className="btn btn-primary r4-primary"
            data-testid={`rule-rollback-btn-${activeRule.rule_id}-v${target.version}`}
            disabled={busy || !hasProof || !confirmed}
            onClick={() => void onRollback(target.version, stepUpProofId.trim())}>
            {copy.rollbackBtn}{target.version}
          </button>}
          {canDisable && (!section || needsConfirmation) && (
            <button
              type="button"
              className="btn btn-danger touch-target"
              data-testid="rule-disable-btn"
              disabled={busy || !activeRule || !hasProof || (needsConfirmation && !confirmed) || stepUpIntent !== "CR-09.rule.disable.v1"}
              onClick={() => void onDisable(stepUpProofId.trim())}
              style={{
                minHeight: "44px",
                flex: "1 1 140px",
                maxWidth: "100%",
                boxSizing: "border-box",
              }}
            >
              {copy.disableBtn}
            </button>
          )}
        </div>
      </div>
      </>}

      {(!section || section === "history") && <>
      {/* 3. Immutable Version History & Rollback */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.historyHeading}</strong>
        {!activeRule ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.noActiveRule}
          </p>
        ) : sortedVersions.length === 0 ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.historyEmpty}
          </p>
        ) : (
          <div className="stack-xs" style={{ minWidth: 0 }}>
            {sortedVersions.map((v) => {
              const stStyle = ruleStateTone(v.state);
              const stLabel = term(v.state);
              const isRollbackTarget =
                !personal && canRollback &&
                v.state.toUpperCase() === "PUBLISHED" &&
                v.version < activeRule.current_version;

              return (
                <article
                  key={`${activeRule.rule_id}-v${v.version}`}
                  className="card-subtle rules-card stack-xs"
                  data-testid={`rule-history-row-${activeRule.rule_id}-v${v.version}`}
                  style={{
                    minWidth: 0,
                    maxWidth: "100%",
                    boxSizing: "border-box",
                    overflowWrap: "anywhere",
                  }}
                >
                  <div
                    style={{
                      display: "flex",
                      flexWrap: "wrap",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: "8px",
                      minWidth: 0,
                    }}
                  >
                    <strong className="text-sm">
                      {versionText} {v.version}
                    </strong>
                    <StatusBadge
                      tone={stStyle.tone}
                      icon={stStyle.icon}
                      label={stLabel}
                      role="status"
                    />
                  </div>

                  <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
                    {copy.savedAtLabel}: {new Date(v.saved_at).toLocaleString(ru ? "ru-RU" : "en")}
                    {technical(ru, { rule_id: activeRule.rule_id, updated_by: v.updated_by, state: v.state })}
                  </div>

                  {personal && <details>
                    <summary>{locale === "ru" ? "Сохранённая версия" : "Saved version"} · {term(v.spec.trigger, ru ? "Событие" : "Event")}
                      {" · "}{locale === "ru" ? "Приоритет" : "Priority"} {v.spec.priority ?? 0}</summary>
                    <RuleSentence spec={v.spec} locale={locale} saved />
                    <details data-testid="saved-rule-json">
                      <summary>{ru ? "Технические данные · JSON" : "Technical details · JSON"}</summary>
                      <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{JSON.stringify(v.spec, null, 2)}</pre>
                    </details>
                  </details>}
                  {v.rolled_back_from_version !== null && (
                    <div className="text-xs">
                      <StatusBadge
                        tone="info"
                        icon="↺"
                        label={`${copy.rolledBackFromPrefix}${v.rolled_back_from_version}`}
                      />
                    </div>
                  )}

                  {isRollbackTarget && (
                    <button
                      type="button"
                      className="btn btn-secondary touch-target"
                      data-testid={`rule-rollback-btn-${activeRule.rule_id}-v${v.version}`}
                      disabled={busy || !hasProof || stepUpIntent !== "CR-09.rule.rollback.v1"}
                      onClick={() => void onRollback(v.version, stepUpProofId.trim())}
                      style={{
                        minHeight: "44px",
                        width: "100%",
                        maxWidth: "100%",
                        boxSizing: "border-box",
                      }}
                    >
                      {copy.rollbackBtn}
                      {v.version}
                    </button>
                  )}
                </article>
              );
            })}
          </div>
        )}
      </div>
      </>}

      {(!section || section === "diagnostics") && <>
      {section && counters}
      {/* 4. Audit Log */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.auditHeading}</strong>
        <ul
          data-testid="rules-audit-log"
          className="stack-xs"
          style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
        >
          {auditLog.length === 0 ? (
            <li className="text-xs text-muted">{copy.auditEmpty}</li>
          ) : (
            auditLog.map((item) => (
              <li
                key={item.id}
                className="card-subtle text-xs stack-xs"
                style={{
                  minWidth: 0,
                  maxWidth: "100%",
                  boxSizing: "border-box",
                  overflowWrap: "anywhere",
                }}
              >
                <div
                  style={{
                    display: "flex",
                    flexWrap: "wrap",
                    justifyContent: "space-between",
                    gap: "6px",
                  }}
                >
                  <strong>{term(item.command_id, ru ? "Действие с правилом" : "Rule activity")} · {versionText} {item.version}</strong>
                  <span className="text-muted">{new Date(item.at).toLocaleString(ru ? "ru-RU" : "en")}</span>
                </div>
                <div>{term(item.outcome_state, ru ? "Результат в подробностях" : "See details for result")}</div>
                {technical(ru, { command_id: item.command_id, rule_id: item.rule_id,
                  outcome_state: item.outcome_state, actor_id: item.actor_id, summary: item.summary })}
              </li>
            ))
          )}
        </ul>
      </div>
      </>}
    </section>
  );
}

export default RulePreviewAndHistoryPanel;

const warningStates = {
  QUEUED: ["В очереди", "Queued"],
  RUNNING: ["В обработке", "Processing"],
  UNKNOWN: ["Исход неизвестен", "Unknown outcome"],
  CONFIRMED: ["Подтверждена запись операции", "Operation record confirmed"],
  CANCELLED: ["Отменено", "Cancelled"],
  FAILED: ["Ошибка", "Failed"],
  SUPERSEDED: ["Заменено", "Superseded"],
  EXPIRED: ["Срок истёк", "Expired"],
} as const;

function WarningOperations({ count, states, blockers, ru }: {
  count: number; states?: readonly (string | null)[]; blockers?: readonly (string | null)[]; ru: boolean;
}) {
  if (!count) return null;
  const valid = Array.isArray(states) && states.length === count && count <= 8;
  const unavailable = ru ? "Нет проверенной записи" : "No verified record";
  return <div data-testid="warning-operations">
    <strong>{ru ? "Предупреждения участнику" : "Member warnings"}</strong>
    {valid ? states.map((state, index) => {
      // The server reports one combined blocker. It cannot identify a member's consent choice.
      const blocked = state === "QUEUED" && Array.isArray(blockers) && blockers.length === count
        && blockers[index] === "WARN_DELIVERY_INTENT_MISSING";
      if (blocked) return <div key={index} role="status">
        {index + 1} · {ru ? "Отправка заблокирована" : "Sending blocked"}
        <p>{ru
          ? "Бот не отправил предупреждение. Не подтверждена возможность написать участнику лично или нет утверждённого текста предупреждения."
          : "The bot did not send this warning. Permission to message the member privately is unverified or the approved text is missing."}</p>
      </div>;
      const label = typeof state === "string" && Object.prototype.hasOwnProperty.call(warningStates, state)
        ? warningStates[state as keyof typeof warningStates][ru ? 0 : 1] : unavailable;
      return <div key={index}>{index + 1} · {label}</div>;
    }) : <div>{unavailable}</div>}
    <small>{ru ? "Статус операции не подтверждает доставку участнику."
      : "Operation status does not confirm delivery to the member."}</small>
  </div>;
}

function RuleMatches({ rule, ru, onCorrect }: { rule: RuleDetailWire; ru: boolean; onCorrect?: (kind: string) => void }) {
  const [version, choose] = useState("");
  const history = rule.matches;
  const published = rule.versions.filter(v => v.state === "PUBLISHED" && v.spec.enabled);
  const available = Array.isArray(history) && history.length <= 50 && history.every(item =>
    item && published.some(v => v.version === item.version) &&
    typeof item.at === "string" && item.at.endsWith("Z") && Number.isFinite(Date.parse(item.at)) &&
    Number.isSafeInteger(item.planned_actions) && item.planned_actions >= 1 && item.planned_actions <= 8);
  const rows = available ? history.filter(item => !version || String(item.version) === version) : [];
  return <section className="card-subtle stack-xs" data-testid="rule-matches">
    <h3>{ru ? "История срабатываний" : "Match history"}</h3>
    <small>{ru ? "До 50 последних совпадений по событиям провайдера. Предпросмотры сюда не входят. Планирование действия не подтверждает его выполнение."
      : "Up to 50 recent matches on provider events. Previews are excluded. A planned action does not confirm execution."}</small>
    {!available ? <p role="status">{ru ? "История срабатываний недоступна." : "Match history unavailable."}</p> : <>
      {published.length > 0 && <details>
        <summary>{ru ? "Фильтры" : "Filters"} · {version ? 1 : 0}</summary>
        <label className="field-group stack-xs">
        {ru ? "Опубликованные версии" : "Published versions"}
        <select className="select" value={version} data-testid="match-version" onChange={e => choose(e.target.value)}>
          <option value="">{ru ? "Все версии" : "All versions"}</option>
          {published.map(v => <option key={v.version} value={v.version}>v{v.version}</option>)}
        </select>
        </label>
        {version && <button className="btn" type="button" onClick={() => choose("")}>{ru ? "Сбросить" : "Clear"}</button>}
      </details>}
      {!rows.length ? <p>{ru ? "В доступной истории нет совпадений для выбранных версий."
        : "No matches for these versions in the available history."}</p> :
        <ol className="stack-xs">
          {rows.map((item, index) => <li key={index} data-testid="match-entry">
            <strong>v{item.version}</strong> · <time dateTime={item.at}>{new Date(item.at).toLocaleString(ru ? "ru-RU" : "en")}</time>
            <div>{ru ? "Запланировано действий" : "Planned actions"} · {item.planned_actions}</div>
            <WarningOperations ru={ru} states={item.warning_operations} blockers={item.warning_blockers}
              count={published.find(v => v.version === item.version)?.spec.actions.filter(a => a.type === "warn").length ?? 0} />
            <details data-testid="review-match">
              <summary>{ru ? "Пересмотреть возможное ложное срабатывание" : "Review a possible false positive"}</summary>
              {(() => {
                const original = published.find(v => v.version === item.version)!;
                const kind = item.fact_kind;
                const known = original.spec.trigger === "MODERATION_FACT" &&
                  (kind === "TELEGRAM_MEMBERSHIP_PRESENT" || kind === "TELEGRAM_MEMBERSHIP_ABSENT");
                return <>
                  <p>{ru ? "Условия и реакции на момент срабатывания" : "Conditions and actions at match time"}</p>
                  <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{JSON.stringify({
                    fact_kind: kind, trigger: original.spec.trigger, predicate: original.spec.predicate, actions: original.spec.actions,
                  }, null, 2)}</pre>
                  {known ? <p>{terms[kind][ru ? 0 : 1]} · {ru ? "Количество" : "Count"}: 1</p> : <p>{ru ? "Тип факта недоступен." : "Fact type unavailable."}</p>}
                  <p>{ru ? "Пересмотр не отменяет прошлые меры и не изменяет историю."
                    : "Review leaves past measures and history unchanged."}</p>
                  {known && onCorrect && <>
                    <p>{ru ? `Исключение затронет все факты этого типа для текущей версии v${rule.current_version}. Проверьте черновик до публикации.`
                      : `This exception covers all facts of this type in current v${rule.current_version}. Review the draft before publishing.`}</p>
                    <button type="button" className="btn" data-testid="prepare-exception"
                      onClick={() => onCorrect(kind)}>{ru ? "Подготовить исключение в редакторе" : "Prepare an exception in the editor"}</button>
                  </>}
                </>;
              })()}
            </details>
          </li>)}
        </ol>}
    </>}
  </section>;
}
