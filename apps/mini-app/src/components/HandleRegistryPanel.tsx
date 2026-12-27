import { SafeDialog } from "./SafeDialog";
import { useEffect, useState } from "react";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface HandleRecordView {
  readonly reservation_id: string;
  readonly normalized_handle: string;
  readonly owner_subject_id?: string | null;
  readonly state: string;
  readonly generation: number;
  readonly handle_link_token?: string;
  readonly last_reissue_reason?: string | null;
  readonly version: number;
  readonly updated_at?: string;
}

export interface HandleAvailabilityView {
  readonly normalized_handle: string;
  readonly available: boolean;
  readonly status_code: string;
  readonly lookups_used?: number;
  readonly lookups_limit?: number;
}

export interface HandleRegistryPanelProps {
  readonly locale: "ru" | "en";
  readonly busy: boolean;
  readonly subjectId: string;
  readonly canReissue: boolean;
  readonly hasStepUpProof: boolean;
  readonly handleRecords: readonly HandleRecordView[];
  readonly availabilityResult: HandleAvailabilityView | null;
  readonly onCheckAvailability: (handle: string) => void;
  readonly onClaimHandle: (handle: string) => void;
  readonly onReleaseHandle: (handle: string, generation: number) => void;
  readonly onMintReissueStepUp: (reservationId: string) => void;
  readonly onApproveReissue: (
    reservationId: string,
    generation: number,
    decision: "APPROVE" | "DENY",
    reasonCode: string,
  ) => void;
}

interface HandleRegistryCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly privacyNote: string;
  readonly queryLabel: string;
  readonly checkBtn: string;
  readonly claimBtn: string;
  readonly releaseBtn: string;
  readonly availIdle: string;
  readonly availFree: string;
  readonly availClaimed: string;
  readonly availQuarantined: string;
  readonly lookupsPrefix: string;
  readonly recordsHeading: string;
  readonly recordsEmpty: string;
  readonly generationPrefix: string;
  readonly generationNone: string;
  readonly reissueHeading: string;
  readonly reissueReasonLabel: string;
  readonly stepUpBtn: string;
  readonly stepUpReady: string;
  readonly stepUpMissing: string;
  readonly approveReissueBtn: string;
  readonly reissueRestrictedHint: string;
}

const COPY: Record<"ru" | "en", HandleRegistryCopy> = {
  ru: {
    heading: "Глобальный реестр хэндлов",
    subtitle:
      "Проверка доступности без раскрытия владельца, атомарный захват, карантин после освобождения и перевыпуск с Step-Up и инкрементом поколения.",
    privacyNote:
      "Проверка доступности возвращает только статус (AVAILABLE / CLAIMED / QUARANTINED) и никогда не раскрывает owner_subject_id.",
    queryLabel: "Хэндл (@handle или 3..24 a-z0-9_)",
    checkBtn: "Проверить доступность",
    claimBtn: "Занять хэндл",
    releaseBtn: "Освободить (в карантин)",
    availIdle: "Проверка не выполнялась",
    availFree: "Свободен (AVAILABLE)",
    availClaimed: "Занят (CLAIMED)",
    availQuarantined: "На карантине (QUARANTINED)",
    lookupsPrefix: "запросов",
    recordsHeading: "Записи хэндлов",
    recordsEmpty: "Записей хэндлов пока нет.",
    generationPrefix: "Поколение",
    generationNone: "Поколение: нет активной записи",
    reissueHeading: "Перевыпуск из карантина (Step-Up)",
    reissueReasonLabel: "Код причины перевыпуска",
    stepUpBtn: "Подтвердить Step-Up для перевыпуска",
    stepUpReady: "Step-Up подтверждён",
    stepUpMissing: "Требуется Step-Up",
    approveReissueBtn: "Одобрить перевыпуск (+поколение)",
    reissueRestrictedHint: "Перевыпуск из карантина требует права portal.handle.reissue.",
  },
  en: {
    heading: "Global Handle Registry",
    subtitle:
      "Owner-blind availability check, atomic claim, release-to-quarantine protection, and Step-Up reissue with generation advance.",
    privacyNote:
      "Availability checks return status only (AVAILABLE / CLAIMED / QUARANTINED) and never disclose owner_subject_id.",
    queryLabel: "Handle (@handle or 3..24 a-z0-9_)",
    checkBtn: "Check availability",
    claimBtn: "Claim handle",
    releaseBtn: "Release (quarantine)",
    availIdle: "Not checked yet",
    availFree: "Available (AVAILABLE)",
    availClaimed: "Claimed (CLAIMED)",
    availQuarantined: "Quarantined (QUARANTINED)",
    lookupsPrefix: "lookups",
    recordsHeading: "Handle Records",
    recordsEmpty: "No handle records yet.",
    generationPrefix: "Generation",
    generationNone: "Generation: none",
    reissueHeading: "Quarantine Reissue Review (Step-Up)",
    reissueReasonLabel: "Reissue reason code",
    stepUpBtn: "Mint Step-Up for reissue",
    stepUpReady: "Step-Up ready",
    stepUpMissing: "Step-Up required",
    approveReissueBtn: "Approve reissue (+gen)",
    reissueRestrictedHint: "Quarantine reissue review requires portal.handle.reissue capability.",
  },
};

function normalizeHandleLocal(raw: string): string {
  return raw.trim().replace(/^@+/, "").toLowerCase();
}

function handleStateTone(state: string): StatusTone {
  const upper = state.toUpperCase();
  if (upper === "AVAILABLE") {
    return "ok";
  }
  if (upper === "CLAIMED") {
    return "info";
  }
  if (upper === "QUARANTINED") {
    return "warn";
  }
  return "neutral";
}

export function HandleRegistryPanel({
  locale,
  busy,
  subjectId,
  canReissue,
  hasStepUpProof,
  handleRecords,
  availabilityResult,
  onCheckAvailability,
  onClaimHandle,
  onReleaseHandle,
  onMintReissueStepUp,
  onApproveReissue,
}: HandleRegistryPanelProps) {
  const copy = COPY[locale];

  const [queryInput, setQueryInput] = useState<string>("@Nova_Handle");
  const [selectedReservationId, setSelectedReservationId] = useState<string>("");
  const [reissueReason, setReissueReason] = useState<string>("COOLDOWN_VERIFIED");

  const normalizedQuery = normalizeHandleLocal(queryInput);

  const activeRecord =
    handleRecords.find((r) => r.reservation_id === selectedReservationId) ??
    handleRecords.find((r) => r.normalized_handle === normalizedQuery) ??
    handleRecords[0] ??
    null;

  const releaseCandidate =
    handleRecords.find(
      (r) =>
        r.state === "CLAIMED" &&
        r.normalized_handle === normalizedQuery &&
        (!r.owner_subject_id || r.owner_subject_id === subjectId),
    ) ??
    handleRecords.find(
      (r) =>
        r.state === "CLAIMED" &&
        (!r.owner_subject_id || r.owner_subject_id === subjectId),
    ) ??
    activeRecord;

  const reissueCandidate =
    handleRecords.find(
      (r) => r.state === "QUARANTINED" && r.normalized_handle === normalizedQuery,
    ) ??
    handleRecords.find((r) => r.state === "QUARANTINED") ??
    activeRecord;

  const availMeta = (() => {
    if (!availabilityResult) {
      return { tone: "neutral" as StatusTone, icon: "•", label: copy.availIdle };
    }
    const code = availabilityResult.status_code.toUpperCase();
    const suffix =
      availabilityResult.lookups_used !== undefined &&
      availabilityResult.lookups_limit !== undefined
        ? ` · ${copy.lookupsPrefix} ${availabilityResult.lookups_used}/${availabilityResult.lookups_limit}`
        : "";
    if (code === "AVAILABLE" || availabilityResult.available) {
      return {
        tone: "ok" as StatusTone,
        icon: "✓",
        label: `@${availabilityResult.normalized_handle}: ${copy.availFree}${suffix}`,
      };
    }
    if (code === "QUARANTINED") {
      return {
        tone: "warn" as StatusTone,
        icon: "!",
        label: `@${availabilityResult.normalized_handle}: ${copy.availQuarantined}${suffix}`,
      };
    }
    return {
      tone: "info" as StatusTone,
      icon: "i",
      label: `@${availabilityResult.normalized_handle}: ${copy.availClaimed}${suffix}`,
    };
  })();

  const genLabel = activeRecord
    ? `${copy.generationPrefix} #${activeRecord.generation} (${activeRecord.state} · @${activeRecord.normalized_handle})`
    : copy.generationNone;

  return (
    <section
      className="card portal-card stack-md"
      data-testid="handle-registry-panel"
      style={{ minWidth: 0, maxWidth: "100%", overflowWrap: "anywhere" }}
    >
      <div className="stack-xs">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.heading}</h2>
          <StatusBadge
            tone={activeRecord ? handleStateTone(activeRecord.state) : "neutral"}
            label={genLabel}
            testId="handle-generation-badge"
            role="status"
          />
        </div>
        <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
          {copy.subtitle}
        </p>
        <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
          {copy.privacyNote}
        </p>
      </div>

      <div className="stack-sm">
        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.queryLabel}</span>
          <input
            type="text"
            className="field-input"
            data-testid="handle-query-input"
            value={queryInput}
            disabled={busy}
            onChange={(e) => setQueryInput(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px", alignItems: "center" }}>
          <StatusBadge
            tone={availMeta.tone}
            icon={availMeta.icon}
            label={availMeta.label}
            testId="handle-availability-badge"
            role="status"
          />
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          <button
            type="button"
            className="btn touch-target"
            data-testid="handle-check-btn"
            disabled={busy || !queryInput.trim()}
            onClick={() => onCheckAvailability(queryInput.trim())}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.checkBtn}
          </button>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="handle-claim-btn"
            disabled={busy || !queryInput.trim()}
            onClick={() => onClaimHandle(queryInput.trim())}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.claimBtn}
          </button>
          <button
            type="button"
            className="btn touch-target"
            data-testid="handle-release-btn"
            disabled={busy || !releaseCandidate}
            onClick={() => {
              if (!releaseCandidate) return;
              onReleaseHandle(
                releaseCandidate.normalized_handle,
                releaseCandidate.generation,
              );
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.releaseBtn}
          </button>
        </div>
      </div>

      <div className="stack-xs">
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.recordsHeading}</h3>
        {handleRecords.length === 0 ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
            {copy.recordsEmpty}
          </p>
        ) : (
          <ul
            style={{
              listStyle: "none",
              padding: 0,
              margin: 0,
              display: "flex",
              flexDirection: "column",
              gap: "6px",
            }}
          >
            {handleRecords.map((rec) => {
              const selected = activeRecord?.reservation_id === rec.reservation_id;
              return (
                <li
                  key={rec.reservation_id}
                  onClick={() => setSelectedReservationId(rec.reservation_id)}
                  style={{
                    padding: "8px 10px",
                    borderRadius: "6px",
                    cursor: "pointer",
                    border: selected
                      ? "2px solid var(--accent-primary, #0F766E)"
                      : "1px solid var(--border-hairline, #CBD5E1)",
                    fontSize: "0.8125rem",
                  }}
                >
                  <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", gap: "6px" }}>
                    <strong>@{rec.normalized_handle}</strong>
                    <StatusBadge
                      tone={handleStateTone(rec.state)}
                      label={`${rec.state} · gen #${rec.generation}`}
                    />
                  </div>
                  <div className="muted" style={{ marginTop: "4px" }}>
                    <code>{rec.reservation_id}</code> · v{rec.version}
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </div>

      <div className="stack-sm">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "6px",
          }}
        >
          <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.reissueHeading}</h3>
          <StatusBadge
            tone={hasStepUpProof ? "ok" : "warn"}
            icon={hasStepUpProof ? "✓" : "!"}
            label={hasStepUpProof ? copy.stepUpReady : copy.stepUpMissing}
          />
        </div>

        {!canReissue ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
            {copy.reissueRestrictedHint}
          </p>
        ) : null}

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.reissueReasonLabel}</span>
          <input
            type="text"
            className="field-input"
            value={reissueReason}
            disabled={busy}
            onChange={(e) => setReissueReason(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          <button
            type="button"
            className="btn touch-target"
            data-testid="handle-reissue-stepup-btn"
            disabled={busy || !canReissue || !reissueCandidate}
            onClick={() => {
              if (!reissueCandidate) return;
              onMintReissueStepUp(reissueCandidate.reservation_id);
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.stepUpBtn}
          </button>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="handle-reissue-approve-btn"
            disabled={busy || !canReissue || !hasStepUpProof || !reissueCandidate}
            onClick={() => {
              if (!reissueCandidate) return;
              onApproveReissue(
                reissueCandidate.reservation_id,
                reissueCandidate.generation,
                "APPROVE",
                reissueReason.trim() || "COOLDOWN_VERIFIED",
              );
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.approveReissueBtn}
          </button>
        </div>
      </div>
    </section>
  );
}

export default HandleRegistryPanel;
type PersonalHandleProps = Pick<
  HandleRegistryPanelProps,
  | "locale"
  | "busy"
  | "subjectId"
  | "handleRecords"
  | "availabilityResult"
  | "onCheckAvailability"
  | "onClaimHandle"
  | "onReleaseHandle"
> & {
  clearAvailability: () => void;
};

export function PersonalHandlePanel(props: PersonalHandleProps & { shown?: boolean }) {
  const { locale, busy, handleRecords, availabilityResult } = props;
  const ru = locale === "ru";
  const [input, setInput] = useState("");
  const [release, setRelease] = useState<string | null>(null);
  useEffect(() => { if (props.shown === false) setRelease(null); }, [props.shown]);
  const valid = /^@?[a-zA-Z0-9_]{3,24}$/.test(input.trim());
  const handle = normalizeHandleLocal(input);
  const own = handleRecords.filter(
    (record) => record.owner_subject_id === props.subjectId && record.state === "CLAIMED",
  );
  const mine = valid && own.some(record => record.normalized_handle === handle);
  const checked =
    !mine && valid && availabilityResult?.normalized_handle === handle ? availabilityResult : null;
  const free = checked?.available === true && checked.status_code === "AVAILABLE";
  const remaining = checked?.lookups_limit != null && checked.lookups_used != null &&
    Number.isSafeInteger(checked.lookups_limit) && Number.isSafeInteger(checked.lookups_used) &&
    checked.lookups_used >= 0 && checked.lookups_limit >= checked.lookups_used
    ? checked.lookups_limit - checked.lookups_used : null;

  return (
    <section className="stack-sm" data-testid="handle-registry-panel">
      <h3>{ru ? "Имя пользователя" : "Username"}</h3>
      {own.map((record) => (
        <div className="stack-xs" key={record.reservation_id}>
          <strong>@{record.normalized_handle}</strong>
          {release === record.reservation_id ? (
            <SafeDialog open title={(ru ? "Освободить @" : "Release @") + record.normalized_handle + "?"}
              testId="release-dialog" onClose={() => setRelease(null)}>
              <p className="text-sm">
                {ru
                  ? "Имя будет недоступно 30 дней. Затем для повторной выдачи потребуется независимая проверка."
                  : "The username will be unavailable for 30 days. Reissue then requires independent review."}
              </p>
              <button
                type="button"
                className="r4-danger"
                disabled={busy}
                data-testid="handle-release-confirm"
                onClick={() => {
                  setRelease(null);
                  props.onReleaseHandle(record.normalized_handle, record.generation);
                }}
              >
                {ru ? "Подтвердить освобождение" : "Confirm release"}
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                disabled={busy}
                onClick={() => setRelease(null)}
              >
                {ru ? "Отмена" : "Cancel"}
              </button>
            </SafeDialog>
          ) : (
            <>
              <p className="text-sm" data-testid="release-hint">
                {busy
                  ? (ru ? "Дождитесь завершения запроса." : "Wait for the request to finish.")
                  : (ru ? "Нажмите «Освободить имя», затем подтвердите действие. Вводить имя повторно не нужно."
                        : "Choose “Release username”, then confirm. You don’t need to retype the name.")}
              </p>
              <button
                type="button"
                className="r4-danger"
                disabled={busy}
                data-testid="handle-release-btn"
                onClick={() => setRelease(record.reservation_id)}
              >
                {ru ? "Освободить имя" : "Release username"}
              </button>
            </>
          )}
        </div>
      ))}
      <label>
        {ru ? "Новое имя" : "New username"}
        <input
          className="field-input"
          autoCapitalize="none"
          autoComplete="off"
          spellCheck={false}
          placeholder="@name"
          aria-describedby="handle-format"
          data-testid="handle-query-input"
          value={input}
          disabled={busy}
          onChange={(e) => {
            setInput(e.target.value);
            props.clearAvailability();
          }}
        />
      </label>
      <p id="handle-format" className="text-sm">
        {ru
          ? "3–24 символа, латинские буквы, цифры и _"
          : "3–24 letters (A–Z), numbers or underscores"}
      </p>
      {mine && (
        <p role="status" data-testid="handle-owned">
          {ru ? "Это ваше имя в GENEZIS" : "This is your GENEZIS username"}
        </p>
      )}
      {checked && (
        <p role="status" data-testid="handle-availability-badge">
          @{handle} ·{" "}
          {free
            ? ru
              ? "Свободно"
              : "Available"
            : checked.status_code === "QUARANTINED"
              ? ru
                ? "Временно недоступно"
                : "Temporarily unavailable"
              : ru
                ? "Занято"
                : "Taken"}
        </p>
      )}
      {remaining !== null && (
        <p className="text-sm" data-testid="handle-remaining">
          {ru ? "Осталось проверок" : "Checks remaining"}: {remaining}
        </p>
      )}
      {mine ? null : free ? (
        <button
          type="button"
          className="btn btn-primary"
          data-testid="handle-claim-btn"
          disabled={busy}
          onClick={() => props.onClaimHandle(handle)}
        >
          {ru ? "Занять имя" : "Claim username"}
        </button>
      ) : (
        <button
          type="button"
          className="btn btn-secondary"
          data-testid="handle-check-btn"
          disabled={busy || !valid}
          onClick={() => props.onCheckAvailability(handle)}
        >
          {ru ? "Проверить доступность" : "Check availability"}
        </button>
      )}
    </section>
  );
}
