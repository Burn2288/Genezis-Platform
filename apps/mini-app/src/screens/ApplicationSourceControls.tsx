import "../components/S4R6.css";
import { useId, useLayoutEffect, useRef, useState } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { containsHtmlOrForbiddenControl, MAX_OTHER_TEXT_SCALARS, normalizeNfcTrim } from "../api/onboarding";
import type { FormChoiceView } from "../api/types";
import { SafeDialog } from "../components/SafeDialog";

export type SourceControls = {
  version: number;
  choices: FormChoiceView[];
  can_correct: boolean;
  can_delete: boolean;
  history: { version: number; action: "CORRECT" | "DELETE"; at: string }[];
};

type Props = {
  tenant: string;
  community: string;
  id: string;
  controls: SourceControls;
  busy: boolean;
  en: boolean;
  execute: (mutate: () => Promise<void>, deleting: boolean) => void;
};

export function ApplicationSourceControls({ tenant, community, id, controls, busy, en, execute }: Props) {
  const detailsRef = useRef<HTMLDivElement>(null);
  const clarificationId = useId();
  const reasonId = useId();
  const [mode, open] = useState<"correct" | "delete">();
  const [choice, choose] = useState("");
  const [other, edit] = useState("");
  useLayoutEffect(() => {
    detailsRef.current?.scrollIntoView({ block: "nearest" });
  }, [choice]);
  const t = (ru: string, english: string) => en ? english : ru;
  const deleting = mode === "delete";
  const { version, choices, history } = controls;
  if (!Number.isSafeInteger(version) || version < 1 || !Array.isArray(choices) || !Array.isArray(history)) return null;
  const selected = choices.find(c => c.choice_id === choice);
  const text = selected?.kind === "OTHER" ? normalizeNfcTrim(other) : null;
  function disabledReason() {
    if (busy) return t("Дождитесь завершения операции.", "Wait for the current operation to finish.");
    if ((deleting ? controls.can_delete : controls.can_correct) !== true) {
      return t("Нет прав на это действие.", "You don't have permission for this action.");
    }
    if (deleting) return "";
    if (!choices.length) return t("Нет доступных вариантов.", "No options available.");
    if (!selected) return t("Выберите источник.", "Choose a source.");
    if (text === null) return "";
    if (!text) return t("Уточните источник.", "Specify the source.");
    if (Array.from(text).length > MAX_OTHER_TEXT_SCALARS) {
      return t(`Максимум ${MAX_OTHER_TEXT_SCALARS} символов.`, `Use up to ${MAX_OTHER_TEXT_SCALARS} characters.`);
    }
    return containsHtmlOrForbiddenControl(text)
      ? t("Уберите разметку и управляющие символы.", "Remove markup and control characters.")
      : "";
  }
  const reason = disabledReason();
  function close() {
    open(undefined);
    choose("");
    edit("");
  }

  function confirm() {
    if (!mode || reason) return;
    close();
    execute(async () => {
      const { result } = await callContract<{
        submission_id: string; version: number; state: string; correction_id: string;
      }>(deleting ? "CR-13.submission.delete.v1" : "CR-13.submission.correct.v1", {
        request_id: newRequestId("source"),
        idempotency_key: newIdempotencyKey("source"),
        scope: { kind: "TENANT", tenant_id: tenant, community_id: community },
        expected_version: version,
        input: {
          submission_id: id,
          reason_code: deleting ? "USER_DELETE" : "USER_CORRECTION",
          ...(!deleting && { answer: { choice_id: choice, other_text: text } }),
        },
      }, { mutation: true });
      if (!result.correction_id || result.submission_id !== id || result.version !== version + 1 ||
          result.state !== (deleting ? "DELETION_PENDING" : "CORRECTED")) throw Error();
    }, deleting);
  }

  const change = t("Исправить источник", "Correct source");
  const remove = t("Удалить ответ", "Delete answer");
  return <section data-s4r6="" style={{ display: "flex", flexDirection: "column", gap: 12, minWidth: 0 }}>
    {controls.can_correct && <p className="text-sm text-muted">
      {t("Исправление изменит только ответ в анкете. Данные о переходе сохранятся.",
        "Corrections only change the form answer. Recorded entry details stay the same.")}
    </p>}
    {controls.can_correct && <button disabled={busy} onClick={() => open("correct")}>{change}</button>}
    {controls.can_delete && <button className="r4-danger" disabled={busy} onClick={() => open("delete")}>{remove}</button>}
    <details>
      <summary>
        {t("История корректировок", "Correction history")}
        {history.length > 0 && ` (${history.length})`}
      </summary>
      {!history.length && <p>{t("Изменений пока нет.", "No changes yet.")}</p>}
      <ol className="s4r6-list">{history.map(event => <li key={event.version}>
        {event.action === "DELETE" ? t("Запрошено удаление", "Deletion requested") : t("Ответ исправлен", "Answer corrected")}
        {" · v"}{event.version} · {new Date(event.at).toLocaleString(en ? "en-GB" : "ru-RU")}
      </li>)}</ol>
    </details>
    <SafeDialog open={!!mode} title={deleting ? remove : change} onClose={close}
      footer={<div style={{ display: "grid", width: "100%", gap: 8, gridTemplateColumns: "2fr 1fr" }}>
        <div id={reasonId} role="status" className="text-sm"
          style={{ gridColumn: "1 / -1", lineHeight: 1.3, minHeight: "2.6em" }}>
          {reason}
        </div>
        <button className={deleting ? "r4-danger" : "r4-primary"} type="button" disabled={!!reason} aria-describedby={reason ? reasonId : undefined}
          style={{ minHeight: 48 }} onClick={confirm}>
          {deleting ? t("Подтвердить удаление", "Confirm deletion") : t("Сохранить исправление", "Save correction")}
        </button>
        <button type="button" style={{ minHeight: 48 }} onClick={close}>{t("Отмена", "Cancel")}</button>
      </div>}>
      <style>{`
        .safe-dialog:has(.source-correction-options) {
          height: min(38rem, calc(100dvh - 24px));
        }
        .safe-dialog__body:has(> .source-correction-content) {
          flex: 1 1 auto;
          min-height: 0;
          overflow-y: auto;
          overscroll-behavior: contain;
        }
        .safe-dialog__body > .source-correction-content,
        .safe-dialog:has(.source-correction-content) > .safe-dialog__footer {
          flex-shrink: 0;
        }
      `}</style>
      {deleting ? <p className="source-correction-content">{t("Ответ об источнике и уточнение будут скрыты. Сведения о переходе и история операций сохранятся.",
        "The answer and extra text will be hidden. Observed entry and operation history are retained.")}</p>
        : <fieldset className="at-application source-correction-content source-correction-options s4r6-options">
          <legend>{t("Выберите ответ из исходной анкеты", "Choose an answer from the original form")}</legend>
          {choices.map(c => <label key={c.choice_id} className="at-choice">
            <input type="radio" name="source-correction" checked={choice === c.choice_id}
              onChange={() => { choose(c.choice_id); edit(""); }} />
            <span style={{ minWidth: 0, overflowWrap: "anywhere" }}>{c.label}</span>
          </label>)}
          {selected?.kind === "OTHER" && (
            <div ref={detailsRef} style={{ display: "grid", gap: 8, marginTop: 16, minWidth: 0 }}>
              <label htmlFor={clarificationId}>{t("Уточните ответ", "Specify your answer")}</label>
              <textarea id={clarificationId} rows={3} value={other} onChange={e => edit(e.target.value)}
                style={{ width: "100%", boxSizing: "border-box", font: "inherit", padding: 12,
                  border: "1px solid var(--border-strong)", borderRadius: 12, resize: "vertical" }} />
            </div>
          )}
        </fieldset>}
    </SafeDialog>
  </section>;
}
