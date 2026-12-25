import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface AntiSpamPolicyView {
  readonly policy_id: string;
  readonly version: number;
  readonly resource_id: string;
  readonly denied_links: readonly string[];
  readonly text_exceptions: readonly string[];
  readonly subject_allowlist: readonly string[];
  readonly action_intent: string;
  readonly updated_at?: string;
}

export interface AntiProfanityPolicyView {
  readonly policy_id: string;
  readonly version: number;
  readonly resource_id: string;
  readonly policy_locale: string;
  readonly prohibited_tokens: readonly string[];
  readonly quoted_context_exempt: boolean;
  readonly action_intent: string;
  readonly updated_at?: string;
}

export interface DetectorReviewItemView {
  readonly review_item_id: string;
  readonly version: number;
  readonly resource_id: string;
  readonly subject_id: string;
  readonly source_kind: string;
  readonly policy_id: string;
  readonly policy_locale?: string | null;
  readonly matched_token_or_domain?: string | null;
  readonly action_intent: string;
  readonly decision: string;
  readonly decision_reason?: string | null;
  readonly decided_by?: string | null;
  readonly created_at?: string;
  readonly updated_at?: string;
}

export interface DetectorEvalResultView {
  readonly evaluation_id: string;
  readonly state: string;
  readonly policy_kind: string;
  readonly policy_locale?: string | null;
  readonly exemption_reason?: string | null;
  readonly matched_rule_id: string;
  readonly matched_token_or_domain?: string | null;
  readonly action_intent?: string | null;
  readonly review_item_id?: string | null;
}

export interface AntiSpamProfanityPanelProps {
  readonly locale: "ru" | "en";
  readonly busy: boolean;
  readonly canEvaluate: boolean;
  readonly canManagePolicy: boolean;
  readonly canDecideReview: boolean;
  readonly antiSpamPolicy: AntiSpamPolicyView | null;
  readonly antiProfanityRu: AntiProfanityPolicyView | null;
  readonly antiProfanityEn: AntiProfanityPolicyView | null;
  readonly reviewItems: readonly DetectorReviewItemView[];
  readonly policyKind: "ANTI_SPAM" | "ANTI_PROFANITY";
  readonly policyLocale: "RU" | "EN";
  readonly subjectInput: string;
  readonly eventIdInput: string;
  readonly messageInput: string;
  readonly contextExempt: boolean;
  readonly allowlistSubjectInput: string;
  readonly textExceptionInput: string;
  readonly lastEvalResult: DetectorEvalResultView | null;
  readonly onPolicyKindChange: (value: "ANTI_SPAM" | "ANTI_PROFANITY") => void;
  readonly onPolicyLocaleChange: (value: "RU" | "EN") => void;
  readonly onSubjectInputChange: (value: string) => void;
  readonly onEventIdInputChange: (value: string) => void;
  readonly onMessageInputChange: (value: string) => void;
  readonly onContextExemptChange: (value: boolean) => void;
  readonly onAllowlistSubjectInputChange: (value: string) => void;
  readonly onTextExceptionInputChange: (value: string) => void;
  readonly onEvaluate: () => Promise<void> | void;
  readonly onUpdatePolicy: () => Promise<void> | void;
  readonly onDecideReview: (
    reviewItemId: string,
    decision: "CONFIRMED" | "FALSE_POSITIVE",
  ) => Promise<void> | void;
}

interface PanelCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly policyKindLabel: string;
  readonly kindAntiSpam: string;
  readonly kindAntiProfanity: string;
  readonly policyLocaleLabel: string;
  readonly localeRu: string;
  readonly localeEn: string;
  readonly rawTokensHeading: string;
  readonly rawTokensHint: string;
  readonly noTokens: string;
  readonly spamSummaryHeading: string;
  readonly deniedLinksLabel: string;
  readonly textExceptionsLabel: string;
  readonly allowlistLabel: string;
  readonly noneValue: string;
  readonly evalSectionHeading: string;
  readonly subjectLabel: string;
  readonly eventIdLabel: string;
  readonly messageLabel: string;
  readonly contextExemptLabel: string;
  readonly evaluateBtn: string;
  readonly evaluatingBtn: string;
  readonly evalResultLabel: string;
  readonly evalNotRun: string;
  readonly exemptionLabel: string;
  readonly matchedLabel: string;
  readonly policyUpdateHeading: string;
  readonly allowlistInputLabel: string;
  readonly textExceptionInputLabel: string;
  readonly savePolicyBtn: string;
  readonly savingPolicyBtn: string;
  readonly policyReadOnlyNotice: string;
  readonly reviewHeading: string;
  readonly reviewEmpty: string;
  readonly confirmBtn: string;
  readonly falsePositiveBtn: string;
  readonly decisionPending: string;
  readonly decisionConfirmed: string;
  readonly decisionFalsePositive: string;
  readonly actionIntentLabel: string;
  readonly matchedTokenLabel: string;
}

const COPY: Record<"ru" | "en", PanelCopy> = {
  ru: {
    heading: "Антиспам и антимат (с исключениями)",
    subtitle:
      "Проверка сообщений по правилам ссылок и локализованным спискам токенов без перевода исходных токенов политики.",
    policyKindLabel: "Тип политики детектора",
    kindAntiSpam: "Антиспам (ANTI_SPAM)",
    kindAntiProfanity: "Антимат (ANTI_PROFANITY)",
    policyLocaleLabel: "Язык политики антимата",
    localeRu: "Русская политика (RU)",
    localeEn: "Английская политика (EN)",
    rawTokensHeading: "Исходные запрещённые токены выбранной политики",
    rawTokensHint:
      "Отображаются строго токены выбранной языковой политики без автоматического перевода при смене языка интерфейса.",
    noTokens: "Токены не заданы.",
    spamSummaryHeading: "Активная политика антиспама",
    deniedLinksLabel: "Запрещённые домены",
    textExceptionsLabel: "Текстовые исключения",
    allowlistLabel: "Белый список участников",
    noneValue: "Нет",
    evalSectionHeading: "Оценка тестового сообщения",
    subjectLabel: "Идентификатор участника (subject_id)",
    eventIdLabel: "Идентификатор события (event_id)",
    messageLabel: "Текст проверяемого сообщения",
    contextExemptLabel: "Исключение цитируемого контекста (context_exempt)",
    evaluateBtn: "Оценить сообщение",
    evaluatingBtn: "Оценка…",
    evalResultLabel: "Результат оценки",
    evalNotRun: "Не оценивалось",
    exemptionLabel: "Причина исключения",
    matchedLabel: "Совпадение",
    policyUpdateHeading: "Исключения и белый список политики",
    allowlistInputLabel: "Добавить участника в белый список",
    textExceptionInputLabel: "Добавить текстовое исключение",
    savePolicyBtn: "Сохранить обновления политики",
    savingPolicyBtn: "Сохранение…",
    policyReadOnlyNotice:
      "Режим просмотра: изменение исключений политики требует право detectors.policy.manage.",
    reviewHeading: "Очередь проверки срабатываний (REVIEW)",
    reviewEmpty: "Записей на ручную проверку пока нет.",
    confirmBtn: "Подтвердить (CONFIRMED)",
    falsePositiveBtn: "Ложное срабатывание (FALSE_POSITIVE)",
    decisionPending: "Ожидает решения (PENDING)",
    decisionConfirmed: "Подтверждено (CONFIRMED)",
    decisionFalsePositive: "Ложное срабатывание (FALSE_POSITIVE)",
    actionIntentLabel: "Действие",
    matchedTokenLabel: "Совпавший токен / домен",
  },
  en: {
    heading: "Anti-Spam & Anti-Profanity (Scoped Policies)",
    subtitle:
      "Evaluates messages against denied links, explicit exceptions, and locale-isolated profanity tokens without translating raw tokens.",
    policyKindLabel: "Detector policy kind",
    kindAntiSpam: "Anti-Spam (ANTI_SPAM)",
    kindAntiProfanity: "Anti-Profanity (ANTI_PROFANITY)",
    policyLocaleLabel: "Profanity policy locale",
    localeRu: "Russian policy (RU)",
    localeEn: "English policy (EN)",
    rawTokensHeading: "Selected policy raw prohibited tokens",
    rawTokensHint:
      "Renders only the selected policy locale raw tokens verbatim without translating when UI language changes.",
    noTokens: "No tokens configured.",
    spamSummaryHeading: "Active anti-spam policy",
    deniedLinksLabel: "Denied links",
    textExceptionsLabel: "Text exceptions",
    allowlistLabel: "Subject allowlist",
    noneValue: "None",
    evalSectionHeading: "Evaluate Sample Message",
    subjectLabel: "Subject ID (subject_id)",
    eventIdLabel: "Event ID (event_id)",
    messageLabel: "Message text to evaluate",
    contextExemptLabel: "Quoted context exemption (context_exempt)",
    evaluateBtn: "Evaluate Message",
    evaluatingBtn: "Evaluating…",
    evalResultLabel: "Evaluation result",
    evalNotRun: "Not evaluated",
    exemptionLabel: "Exemption reason",
    matchedLabel: "Matched",
    policyUpdateHeading: "Policy Allowlist & Exceptions",
    allowlistInputLabel: "Add allowlist subject",
    textExceptionInputLabel: "Add text exception",
    savePolicyBtn: "Save Policy Update",
    savingPolicyBtn: "Saving…",
    policyReadOnlyNotice:
      "Read-only view: updating policy allowlists or exceptions requires detectors.policy.manage.",
    reviewHeading: "Detector Review Queue (REVIEW)",
    reviewEmpty: "No detector review items yet.",
    confirmBtn: "Confirm (CONFIRMED)",
    falsePositiveBtn: "False Positive (FALSE_POSITIVE)",
    decisionPending: "Pending (PENDING)",
    decisionConfirmed: "Confirmed (CONFIRMED)",
    decisionFalsePositive: "False Positive (FALSE_POSITIVE)",
    actionIntentLabel: "Action intent",
    matchedTokenLabel: "Matched token / domain",
  },
};

function evalStateTone(state: string): { tone: StatusTone; icon: string } {
  switch (state.toUpperCase()) {
    case "MATCH":
      return { tone: "warn", icon: "!" };
    case "NO_MATCH":
      return { tone: "ok", icon: "✓" };
    case "STOPPED":
      return { tone: "danger", icon: "×" };
    default:
      return { tone: "neutral", icon: "•" };
  }
}

function reviewDecisionMeta(
  decision: string,
  copy: PanelCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (decision.toUpperCase()) {
    case "CONFIRMED":
      return { tone: "danger", icon: "!", label: copy.decisionConfirmed };
    case "FALSE_POSITIVE":
      return { tone: "ok", icon: "✓", label: copy.decisionFalsePositive };
    case "PENDING":
    default:
      return { tone: "warn", icon: "…", label: copy.decisionPending };
  }
}

export function AntiSpamProfanityPanel({
  locale,
  busy,
  canEvaluate,
  canManagePolicy,
  canDecideReview,
  antiSpamPolicy,
  antiProfanityRu,
  antiProfanityEn,
  reviewItems,
  policyKind,
  policyLocale,
  subjectInput,
  eventIdInput,
  messageInput,
  contextExempt,
  allowlistSubjectInput,
  textExceptionInput,
  lastEvalResult,
  onPolicyKindChange,
  onPolicyLocaleChange,
  onSubjectInputChange,
  onEventIdInputChange,
  onMessageInputChange,
  onContextExemptChange,
  onAllowlistSubjectInputChange,
  onTextExceptionInputChange,
  onEvaluate,
  onUpdatePolicy,
  onDecideReview,
}: AntiSpamProfanityPanelProps) {
  const copy = COPY[locale];

  // CRITICAL: Render ONLY the currently selected policyLocale policy's raw prohibited_tokens verbatim.
  const selectedProfanityPolicy =
    policyLocale === "EN" ? antiProfanityEn : antiProfanityRu;
  const rawTokens = selectedProfanityPolicy?.prohibited_tokens ?? [];

  const evalStyle = lastEvalResult
    ? evalStateTone(lastEvalResult.state)
    : { tone: "neutral" as StatusTone, icon: "•" };
  const evalLabel = lastEvalResult
    ? `${lastEvalResult.state}${
        lastEvalResult.exemption_reason ? ` (${lastEvalResult.exemption_reason})` : ""
      }`
    : copy.evalNotRun;

  const canShowEvalToken =
    Boolean(lastEvalResult?.matched_token_or_domain) &&
    (lastEvalResult?.policy_locale !== "RU" || policyLocale === "RU");

  return (
    <section
      className="card protection-card stack-sm"
      data-testid="anti-spam-profanity-panel"
      aria-label={copy.heading}
      style={{
        minWidth: 0,
        maxWidth: "100%",
        boxSizing: "border-box",
        overflowWrap: "anywhere",
      }}
    >
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, fontSize: "1.0625rem" }}>{copy.heading}</h2>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.subtitle}
        </p>
      </div>

      {/* Policy Kind & Profanity Locale Selectors */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <label className="field-group stack-xs" htmlFor="detector-policy-kind-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.policyKindLabel}
          </span>
          <select
            id="detector-policy-kind-field"
            className="select"
            data-testid="detector-policy-kind-select"
            value={policyKind}
            onChange={(ev) =>
              onPolicyKindChange(ev.target.value as "ANTI_SPAM" | "ANTI_PROFANITY")
            }
            disabled={busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          >
            <option value="ANTI_SPAM">{copy.kindAntiSpam}</option>
            <option value="ANTI_PROFANITY">{copy.kindAntiProfanity}</option>
          </select>
        </label>

        <label className="field-group stack-xs" htmlFor="detector-profanity-locale-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.policyLocaleLabel}
          </span>
          <select
            id="detector-profanity-locale-field"
            className="select"
            data-testid="detector-profanity-locale-select"
            value={policyLocale}
            onChange={(ev) => onPolicyLocaleChange(ev.target.value as "RU" | "EN")}
            disabled={busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          >
            <option value="RU">{copy.localeRu}</option>
            <option value="EN">{copy.localeEn}</option>
          </select>
        </label>
      </div>

      {/* Raw Token Preview (strictly selected policyLocale only) */}
      <div
        className="card-subtle stack-xs"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <strong className="text-xs">
          {copy.rawTokensHeading} ({policyLocale})
        </strong>
        <div
          data-testid="detector-raw-token-preview"
          className="text-xs"
          style={{
            fontFamily: "var(--font-mono, ui-monospace, monospace)",
            overflowWrap: "anywhere",
          }}
        >
          {rawTokens.length > 0 ? rawTokens.join(", ") : copy.noTokens}
        </div>
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.rawTokensHint}
        </p>
      </div>

      {/* Anti-Spam Policy Summary */}
      {antiSpamPolicy && (
        <div
          className="card-subtle stack-xs text-xs"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <strong>
            {copy.spamSummaryHeading} (v{antiSpamPolicy.version})
          </strong>
          <div style={{ overflowWrap: "anywhere" }}>
            <span className="text-muted">{copy.deniedLinksLabel}: </span>
            {antiSpamPolicy.denied_links.length > 0
              ? antiSpamPolicy.denied_links.join(", ")
              : copy.noneValue}
          </div>
          <div style={{ overflowWrap: "anywhere" }}>
            <span className="text-muted">{copy.textExceptionsLabel}: </span>
            {antiSpamPolicy.text_exceptions.length > 0
              ? antiSpamPolicy.text_exceptions.join(", ")
              : copy.noneValue}
          </div>
          <div style={{ overflowWrap: "anywhere" }}>
            <span className="text-muted">{copy.allowlistLabel}: </span>
            {antiSpamPolicy.subject_allowlist.length > 0
              ? antiSpamPolicy.subject_allowlist.join(", ")
              : copy.noneValue}
          </div>
        </div>
      )}

      {/* Evaluation Controls */}
      <div
        className="card-subtle stack-xs"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <strong className="text-sm">{copy.evalSectionHeading}</strong>

        <label className="field-group stack-xs" htmlFor="detector-subject-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.subjectLabel}
          </span>
          <input
            id="detector-subject-field"
            type="text"
            className="input"
            data-testid="detector-subject-input"
            value={subjectInput}
            onChange={(ev) => onSubjectInputChange(ev.target.value)}
            disabled={!canEvaluate || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
        </label>

        <label className="field-group stack-xs" htmlFor="detector-event-id-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.eventIdLabel}
          </span>
          <input
            id="detector-event-id-field"
            type="text"
            className="input"
            data-testid="detector-event-id-input"
            value={eventIdInput}
            onChange={(ev) => onEventIdInputChange(ev.target.value)}
            disabled={!canEvaluate || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
        </label>

        <label className="field-group stack-xs" htmlFor="detector-message-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.messageLabel}
          </span>
          <input
            id="detector-message-field"
            type="text"
            className="input"
            data-testid="detector-message-input"
            value={messageInput}
            onChange={(ev) => onMessageInputChange(ev.target.value)}
            disabled={!canEvaluate || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
        </label>

        <label
          className="touch-target"
          style={{
            display: "flex",
            alignItems: "center",
            gap: "8px",
            minHeight: "44px",
            cursor: !canEvaluate || busy ? "not-allowed" : "pointer",
          }}
        >
          <input
            type="checkbox"
            data-testid="detector-context-exempt-checkbox"
            checked={contextExempt}
            onChange={(ev) => onContextExemptChange(ev.target.checked)}
            disabled={!canEvaluate || busy}
            style={{ width: "20px", height: "20px", flexShrink: 0 }}
          />
          <span className="text-xs">{copy.contextExemptLabel}</span>
        </label>

        <button
          type="button"
          className="btn btn-primary touch-target"
          data-testid="detector-evaluate-btn"
          disabled={!canEvaluate || busy || !subjectInput.trim() || !messageInput.trim()}
          onClick={() => void onEvaluate()}
          style={{
            minHeight: "44px",
            width: "100%",
            maxWidth: "100%",
            boxSizing: "border-box",
          }}
        >
          {busy ? copy.evaluatingBtn : copy.evaluateBtn}
        </button>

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
          <span className="text-xs text-muted">{copy.evalResultLabel}</span>
          <StatusBadge
            tone={evalStyle.tone}
            icon={evalStyle.icon}
            label={evalLabel}
            testId="detector-eval-result-badge"
            role="status"
          />
        </div>

        {lastEvalResult?.exemption_reason && (
          <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
            <strong>{copy.exemptionLabel}:</strong> {lastEvalResult.exemption_reason}
          </div>
        )}
        {canShowEvalToken && lastEvalResult?.matched_token_or_domain && (
          <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
            <strong>{copy.matchedLabel}:</strong> {lastEvalResult.matched_token_or_domain}
          </div>
        )}
      </div>

      {/* Policy Allowlist / Exception Update */}
      {canManagePolicy ? (
        <div
          className="card-subtle stack-xs"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <strong className="text-sm">{copy.policyUpdateHeading}</strong>

          <label className="field-group stack-xs" htmlFor="detector-allowlist-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.allowlistInputLabel}
            </span>
            <input
              id="detector-allowlist-field"
              type="text"
              className="input"
              data-testid="detector-allowlist-subject-input"
              value={allowlistSubjectInput}
              onChange={(ev) => onAllowlistSubjectInputChange(ev.target.value)}
              disabled={busy}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            />
          </label>

          <label className="field-group stack-xs" htmlFor="detector-text-exc-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.textExceptionInputLabel}
            </span>
            <input
              id="detector-text-exc-field"
              type="text"
              className="input"
              data-testid="detector-text-exception-input"
              value={textExceptionInput}
              onChange={(ev) => onTextExceptionInputChange(ev.target.value)}
              disabled={busy}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            />
          </label>

          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="detector-policy-save-btn"
            disabled={
              busy || (!allowlistSubjectInput.trim() && !textExceptionInput.trim())
            }
            onClick={() => void onUpdatePolicy()}
            style={{
              minHeight: "44px",
              width: "100%",
              maxWidth: "100%",
              boxSizing: "border-box",
            }}
          >
            {busy ? copy.savingPolicyBtn : copy.savePolicyBtn}
          </button>
        </div>
      ) : (
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.policyReadOnlyNotice}
        </p>
      )}

      {/* Review Items List */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.reviewHeading}</strong>
        {reviewItems.length === 0 ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.reviewEmpty}
          </p>
        ) : (
          <div className="stack-xs" style={{ minWidth: 0 }}>
            {reviewItems.map((item) => {
              const decMeta = reviewDecisionMeta(item.decision, copy);
              const isPending = item.decision.toUpperCase() === "PENDING";
              const showMatchedToken =
                Boolean(item.matched_token_or_domain) &&
                (item.policy_locale !== "RU" || policyLocale === "RU");

              return (
                <article
                  key={item.review_item_id}
                  className="card-subtle stack-xs"
                  data-testid={`detector-review-row-${item.review_item_id}`}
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
                    <strong className="text-xs" style={{ overflowWrap: "anywhere" }}>
                      {item.source_kind === "GROUP_MESSAGE_BURST"
                        ? (locale === "ru" ? "Всплеск сообщений группы · 10 секунд" : "Group message burst · 10 seconds")
                        : item.source_kind + " · " + item.subject_id}
                    </strong>
                    <StatusBadge
                      tone={decMeta.tone}
                      icon={decMeta.icon}
                      label={decMeta.label}
                      role="status"
                    />
                  </div>

                  <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
                    {copy.actionIntentLabel}: {item.action_intent} · {item.policy_id}
                    {showMatchedToken && item.matched_token_or_domain
                      ? ` · ${copy.matchedTokenLabel}: ${item.matched_token_or_domain}`
                      : ""}
                  </div>

                  {isPending && canDecideReview && (
                    <div
                      className="row-wrap"
                      style={{ display: "flex", flexWrap: "wrap", gap: "8px", minWidth: 0 }}
                    >
                      <button
                        type="button"
                        className="btn btn-danger touch-target"
                        data-testid={`detector-review-confirm-btn-${item.review_item_id}`}
                        disabled={busy}
                        onClick={() => void onDecideReview(item.review_item_id, "CONFIRMED")}
                        style={{ minHeight: "44px", flex: "1 1 130px" }}
                      >
                        {copy.confirmBtn}
                      </button>
                      <button
                        type="button"
                        className="btn btn-secondary touch-target"
                        data-testid={`detector-review-falsepos-btn-${item.review_item_id}`}
                        disabled={busy}
                        onClick={() =>
                          void onDecideReview(item.review_item_id, "FALSE_POSITIVE")
                        }
                        style={{ minHeight: "44px", flex: "1 1 130px" }}
                      >
                        {copy.falsePositiveBtn}
                      </button>
                    </div>
                  )}
                </article>
              );
            })}
          </div>
        )}
      </div>
    </section>
  );
}

export default AntiSpamProfanityPanel;
