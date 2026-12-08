import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface AntiFloodPolicyView {
  readonly policy_id: string;
  readonly version: number;
  readonly window_ms: number;
  readonly threshold: number;
  readonly max_items: number;
  readonly notice_cooldown_seconds: number;
}

export interface FloodWindowItemView {
  readonly provider_message_key: string;
  readonly message_text_hash: string;
  readonly first_received_at_ms: number;
  readonly first_received_at?: string;
}

export interface FloodWindowView {
  readonly window_key: string;
  readonly resource_id: string;
  readonly subject_id: string;
  readonly watermark_at_ms: number;
  readonly watermark_at?: string;
  readonly threshold_active: boolean;
  readonly episode_version: number;
  readonly count: number;
  readonly items: readonly FloodWindowItemView[];
}

export interface SuppressionStateView {
  readonly suppression_key: string;
  readonly subject_id: string;
  readonly notice_kind: string;
  readonly last_accepted_at_ms?: number | null;
  readonly last_accepted_at?: string | null;
  readonly next_eligible_at_ms: number;
  readonly next_eligible_at?: string;
  readonly suppressed_count: number;
}

export interface FloodObserveResultView {
  readonly fact_id: string;
  readonly fact_kind: string;
  readonly count: number;
  readonly threshold: number;
  readonly window_ms: number;
  readonly watermark_at_ms: number;
  readonly episode_version: number;
  readonly dedup_hit: boolean;
  readonly notification_eligible: boolean;
  readonly next_eligible_at_ms?: number | null;
  readonly review_item_id?: string | null;
  readonly review_created: boolean;
}

export interface AntiFloodPanelProps {
  readonly locale: "ru" | "en";
  readonly busy: boolean;
  readonly canEvaluate: boolean;
  readonly floodPolicy: AntiFloodPolicyView | null;
  readonly floodWindows: readonly FloodWindowView[];
  readonly suppressionStates: readonly SuppressionStateView[];
  readonly subjectInput: string;
  readonly msgKeyInput: string;
  readonly textInput: string;
  readonly timestampMsInput: string;
  readonly isEdit: boolean;
  readonly lastFloodResult: FloodObserveResultView | null;
  readonly onSubjectInputChange: (value: string) => void;
  readonly onMsgKeyInputChange: (value: string) => void;
  readonly onTextInputChange: (value: string) => void;
  readonly onTimestampMsInputChange: (value: string) => void;
  readonly onIsEditChange: (value: boolean) => void;
  readonly onObserveFlood: () => Promise<void> | void;
}

interface FloodCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly policyMetaLabel: string;
  readonly subjectLabel: string;
  readonly msgKeyLabel: string;
  readonly textLabel: string;
  readonly timestampLabel: string;
  readonly editCheckboxLabel: string;
  readonly observeBtn: string;
  readonly observingBtn: string;
  readonly countPrefix: string;
  readonly episodePrefix: string;
  readonly noticeEligible: string;
  readonly noticeSuppressed: string;
  readonly noticeIdle: string;
  readonly windowsHeading: string;
  readonly windowsEmpty: string;
  readonly hashPrivacyNote: string;
  readonly watermarkLabel: string;
  readonly hashPrefix: string;
  readonly suppressionHeading: string;
  readonly suppressionEmpty: string;
  readonly colSubject: string;
  readonly colKind: string;
  readonly colNextEligible: string;
  readonly colSuppressed: string;
}

const COPY: Record<"ru" | "en", FloodCopy> = {
  ru: {
    heading: "Антифлуд (скользящее окно и 24ч подавление)",
    subtitle:
      "Дедупликация по ключу сообщения, игнорирование правок, порог 5 сообщений за 10с и скользящее 24ч окно уведомлений без хранения сырого текста.",
    policyMetaLabel: "Параметры окна",
    subjectLabel: "Участник (subject_id)",
    msgKeyLabel: "Ключ сообщения (provider_message_key)",
    textLabel: "Текст сообщения (на сервере сохраняется только SHA-256 хэш)",
    timestampLabel: "Метка времени (UTC ms)",
    editCheckboxLabel: "Это редактирование сообщения (is_edit — игнорируется)",
    observeBtn: "Наблюдать сообщение (FLOOD)",
    observingBtn: "Обработка…",
    countPrefix: "Счётчик окна",
    episodePrefix: "Эпизод",
    noticeEligible: "Уведомление допустимо (ELIGIBLE)",
    noticeSuppressed: "Подавлено 24ч окном (SUPPRESSED)",
    noticeIdle: "Нет данных наблюдения",
    windowsHeading: "Активные окна антифлуда (только хэши)",
    windowsEmpty: "Активных окон антифлуда пока нет.",
    hashPrivacyNote:
      "Сырой текст сообщений никогда не сохраняется в окнах дедупликации — отображаются только SHA-256 хэши.",
    watermarkLabel: "Водяной знак (ms)",
    hashPrefix: "SHA-256",
    suppressionHeading: "Скользящее 24ч подавление уведомлений",
    suppressionEmpty: "Записей 24ч подавления пока нет.",
    colSubject: "Участник",
    colKind: "Тип",
    colNextEligible: "Следующее окно (UTC)",
    colSuppressed: "Подавлено",
  },
  en: {
    heading: "Anti-Flood (Sliding Window & Rolling 24h Suppression)",
    subtitle:
      "Deduplicates by provider message key, ignores edits, enforces 5 msgs / 10s sliding window, and hashes message text without storing raw content.",
    policyMetaLabel: "Window policy",
    subjectLabel: "Subject ID (subject_id)",
    msgKeyLabel: "Message key (provider_message_key)",
    textLabel: "Message text (server persists SHA-256 digest only)",
    timestampLabel: "Observed timestamp (UTC ms)",
    editCheckboxLabel: "Message edit event (is_edit — ignored)",
    observeBtn: "Observe Flood Message",
    observingBtn: "Observing…",
    countPrefix: "Window count",
    episodePrefix: "Episode",
    noticeEligible: "Notice eligible (ELIGIBLE)",
    noticeSuppressed: "Suppressed by 24h gate (SUPPRESSED)",
    noticeIdle: "No observation yet",
    windowsHeading: "Active Flood Windows (Hashes Only)",
    windowsEmpty: "No active flood windows yet.",
    hashPrivacyNote:
      "Raw message text is never persisted in dedup or flood windows — only SHA-256 hashes are displayed.",
    watermarkLabel: "Watermark (ms)",
    hashPrefix: "SHA-256",
    suppressionHeading: "Rolling 24h Notice Suppression",
    suppressionEmpty: "No 24h suppression records yet.",
    colSubject: "Subject",
    colKind: "Kind",
    colNextEligible: "Next eligible (UTC)",
    colSuppressed: "Suppressed",
  },
};

export function AntiFloodPanel({
  locale,
  busy,
  canEvaluate,
  floodPolicy,
  floodWindows,
  suppressionStates,
  subjectInput,
  msgKeyInput,
  textInput,
  timestampMsInput,
  isEdit,
  lastFloodResult,
  onSubjectInputChange,
  onMsgKeyInputChange,
  onTextInputChange,
  onTimestampMsInputChange,
  onIsEditChange,
  onObserveFlood,
}: AntiFloodPanelProps) {
  const copy = COPY[locale];

  const threshold = lastFloodResult?.threshold ?? floodPolicy?.threshold ?? 5;
  const latestWindow = floodWindows[0] ?? null;
  const activeCount = lastFloodResult?.count ?? latestWindow?.count ?? 0;
  const activeEpisode = lastFloodResult?.episode_version ?? latestWindow?.episode_version ?? 0;

  const countTone: StatusTone = activeCount > threshold ? "danger" : "info";
  const noticeTone: StatusTone = !lastFloodResult
    ? "neutral"
    : lastFloodResult.notification_eligible
      ? "ok"
      : "warn";
  const noticeLabel = !lastFloodResult
    ? copy.noticeIdle
    : lastFloodResult.notification_eligible
      ? copy.noticeEligible
      : copy.noticeSuppressed;

  return (
    <section
      className="card protection-card stack-sm"
      data-testid="anti-flood-panel"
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
        {floodPolicy && (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.policyMetaLabel}: {floodPolicy.threshold} / {floodPolicy.window_ms}ms · max{" "}
            {floodPolicy.max_items} · cooldown {floodPolicy.notice_cooldown_seconds}s
          </p>
        )}
      </div>

      {/* Status Badges */}
      <div style={{ display: "flex", flexWrap: "wrap", gap: "8px", minWidth: 0 }}>
        <StatusBadge
          tone={countTone}
          icon={activeCount > threshold ? "!" : "i"}
          label={`${copy.countPrefix}: ${activeCount} / ${threshold}`}
          testId="flood-count-badge"
          role="status"
        />
        <StatusBadge
          tone="neutral"
          icon="•"
          label={`${copy.episodePrefix}: #${activeEpisode}${
            lastFloodResult?.fact_kind ? ` (${lastFloodResult.fact_kind})` : ""
          }`}
          testId="flood-episode-badge"
          role="status"
        />
        <StatusBadge
          tone={noticeTone}
          icon={lastFloodResult?.notification_eligible ? "✓" : "!"}
          label={noticeLabel}
          testId="flood-notice-badge"
          role="status"
        />
      </div>

      {/* Flood Observation Form */}
      <div
        className="card-subtle stack-xs"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <label className="field-group stack-xs" htmlFor="flood-subject-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.subjectLabel}
          </span>
          <input
            id="flood-subject-field"
            type="text"
            className="input"
            data-testid="flood-subject-input"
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

        <label className="field-group stack-xs" htmlFor="flood-msg-key-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.msgKeyLabel}
          </span>
          <input
            id="flood-msg-key-field"
            type="text"
            className="input"
            data-testid="flood-msg-key-input"
            value={msgKeyInput}
            onChange={(ev) => onMsgKeyInputChange(ev.target.value)}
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

        <label className="field-group stack-xs" htmlFor="flood-text-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.textLabel}
          </span>
          <input
            id="flood-text-field"
            type="text"
            className="input"
            data-testid="flood-text-input"
            value={textInput}
            onChange={(ev) => onTextInputChange(ev.target.value)}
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

        <label className="field-group stack-xs" htmlFor="flood-ts-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.timestampLabel}
          </span>
          <input
            id="flood-ts-field"
            type="text"
            className="input"
            data-testid="flood-timestamp-input"
            value={timestampMsInput}
            onChange={(ev) => onTimestampMsInputChange(ev.target.value)}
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
            data-testid="flood-edit-checkbox"
            checked={isEdit}
            onChange={(ev) => onIsEditChange(ev.target.checked)}
            disabled={!canEvaluate || busy}
            style={{ width: "20px", height: "20px", flexShrink: 0 }}
          />
          <span className="text-xs">{copy.editCheckboxLabel}</span>
        </label>

        <button
          type="button"
          className="btn btn-primary touch-target"
          data-testid="flood-observe-btn"
          disabled={!canEvaluate || busy || !subjectInput.trim() || !msgKeyInput.trim()}
          onClick={() => void onObserveFlood()}
          style={{
            minHeight: "44px",
            width: "100%",
            maxWidth: "100%",
            boxSizing: "border-box",
          }}
        >
          {busy ? copy.observingBtn : copy.observeBtn}
        </button>
      </div>

      {/* Flood Windows (Hashes Only — NEVER raw message text) */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.windowsHeading}</strong>
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.hashPrivacyNote}
        </p>
        {floodWindows.length === 0 ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.windowsEmpty}
          </p>
        ) : (
          <div className="stack-xs" style={{ minWidth: 0 }}>
            {floodWindows.map((win) => (
              <div
                key={win.window_key}
                className="card-subtle stack-xs text-xs"
                style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
              >
                <div style={{ overflowWrap: "anywhere" }}>
                  <strong>{win.subject_id}</strong> · {copy.countPrefix}: {win.count} ·{" "}
                  {copy.episodePrefix} #{win.episode_version}
                </div>
                <div className="text-muted" style={{ overflowWrap: "anywhere" }}>
                  {copy.watermarkLabel}: {win.watermark_at ?? String(win.watermark_at_ms)}
                </div>
                {win.items.length > 0 && (
                  <div
                    className="text-muted"
                    style={{
                      fontFamily: "var(--font-mono, ui-monospace, monospace)",
                      overflowWrap: "anywhere",
                    }}
                  >
                    {win.items
                      .slice(-3)
                      .map(
                        (it) =>
                          `${it.provider_message_key}:${copy.hashPrefix}=${it.message_text_hash.slice(0, 12)}`,
                      )
                      .join(" | ")}
                  </div>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Rolling 24h Suppression Table (overflow-x: auto for 320px safety) */}
      <div className="stack-xs" style={{ minWidth: 0, maxWidth: "100%" }}>
        <strong className="text-sm">{copy.suppressionHeading}</strong>
        <div
          style={{
            width: "100%",
            maxWidth: "100%",
            overflowX: "auto",
            boxSizing: "border-box",
          }}
        >
          <table
            data-testid="flood-suppression-table"
            style={{
              width: "100%",
              borderCollapse: "collapse",
              fontSize: "0.75rem",
              textAlign: "left",
            }}
          >
            <thead>
              <tr>
                <th style={{ padding: "6px 8px" }}>{copy.colSubject}</th>
                <th style={{ padding: "6px 8px" }}>{copy.colKind}</th>
                <th style={{ padding: "6px 8px" }}>{copy.colNextEligible}</th>
                <th style={{ padding: "6px 8px" }}>{copy.colSuppressed}</th>
              </tr>
            </thead>
            <tbody>
              {suppressionStates.length === 0 ? (
                <tr>
                  <td colSpan={4} className="text-muted" style={{ padding: "6px 8px" }}>
                    {copy.suppressionEmpty}
                  </td>
                </tr>
              ) : (
                suppressionStates.map((st) => (
                  <tr key={st.suppression_key}>
                    <td style={{ padding: "6px 8px", overflowWrap: "anywhere" }}>
                      {st.subject_id}
                    </td>
                    <td style={{ padding: "6px 8px" }}>{st.notice_kind}</td>
                    <td style={{ padding: "6px 8px", whiteSpace: "nowrap" }}>
                      {st.next_eligible_at ?? String(st.next_eligible_at_ms)}
                    </td>
                    <td style={{ padding: "6px 8px" }}>{st.suppressed_count}</td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  );
}

export default AntiFloodPanel;
