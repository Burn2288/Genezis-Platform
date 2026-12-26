import { useId, useState } from "react";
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
  const clarificationId = useId();
  const [mode, open] = useState<"correct" | "delete">();
  const [choice, choose] = useState("");
  const [other, edit] = useState("");
  const t = (ru: string, english: string) => en ? english : ru;
  const deleting = mode === "delete";
  const { version, choices, history } = controls;
  if (!Number.isSafeInteger(version) || version < 1 || !Array.isArray(choices) || !Array.isArray(history)) return null;
  const selected = choices.find(c => c.choice_id === choice);
  const text = selected?.kind === "OTHER" ? normalizeNfcTrim(other) : null;
  const valid = deleting ? controls.can_delete === true : controls.can_correct === true && selected &&
    (text === null || (text && Array.from(text).length <= MAX_OTHER_TEXT_SCALARS && !containsHtmlOrForbiddenControl(text)));
  function close() {
    open(undefined);
    choose("");
    edit("");
  }

  function confirm() {
    if (busy || !mode || !valid) return;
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
  return <section style={{ display: "flex", flexDirection: "column", gap: 12, minWidth: 0 }}>
    {controls.can_correct && <p className="text-sm text-muted">
      {t("Исправление изменит только ответ в анкете. Данные о переходе сохранятся.",
        "Corrections only change the form answer. Recorded entry details stay the same.")}
    </p>}
    {controls.can_correct && <button disabled={busy} onClick={() => open("correct")}>{change}</button>}
    {controls.can_delete && <button disabled={busy} onClick={() => open("delete")}>{remove}</button>}
    <details>
      <summary>
        {t("История корректировок", "Correction history")}
        {history.length > 0 && ` (${history.length})`}
      </summary>
      {!history.length && <p>{t("Изменений пока нет.", "No changes yet.")}</p>}
      <ol>{history.map(event => <li key={event.version}>
        {event.action === "DELETE" ? t("Запрошено удаление", "Deletion requested") : t("Ответ исправлен", "Answer corrected")}
        {" · v"}{event.version} · {new Date(event.at).toLocaleString(en ? "en-GB" : "ru-RU")}
      </li>)}</ol>
    </details>
    <SafeDialog open={!!mode} title={deleting ? remove : change} onClose={close}>
      {deleting ? <p>{t("Ответ об источнике и уточнение будут скрыты. Сведения о переходе и история операций сохранятся.",
        "The answer and extra text will be hidden. Observed entry and operation history are retained.")}</p>
        : <fieldset className="at-application">
          <legend>{t("Выберите ответ из исходной анкеты", "Choose an answer from the original form")}</legend>
          {choices.map(c => <label key={c.choice_id} className="at-choice">
            <input type="radio" name="source-correction" checked={choice === c.choice_id}
              onChange={() => { choose(c.choice_id); edit(""); }} />
            <span style={{ minWidth: 0, overflowWrap: "anywhere" }}>{c.label}</span>
          </label>)}
          {selected?.kind === "OTHER" && (
            <div style={{ display: "grid", gap: 8, marginTop: 16, minWidth: 0 }}>
              <label htmlFor={clarificationId}>{t("Уточните ответ", "Specify your answer")}</label>
              <textarea id={clarificationId} rows={3} value={other} onChange={e => edit(e.target.value)}
                style={{ width: "100%", boxSizing: "border-box", font: "inherit", padding: 12,
                  border: "1px solid var(--border-strong)", borderRadius: 12, resize: "vertical" }} />
            </div>
          )}
        </fieldset>}
      <button disabled={busy || !valid} onClick={confirm}>
        {deleting ? t("Подтвердить удаление", "Confirm deletion") : t("Сохранить исправление", "Save correction")}
      </button>
      <button onClick={close}>{t("Отмена", "Cancel")}</button>
    </SafeDialog>
  </section>;
}
