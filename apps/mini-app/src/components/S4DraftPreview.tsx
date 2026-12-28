import "./S4R6.css";
import { useId, useState } from "react";
import type { ParsedFormText } from "../api/types";
import { MAX_OTHER_TEXT_SCALARS, scalarLength, containsHtmlOrForbiddenControl } from "../api/onboarding";
import "./s4.css";

type Props = {
  parts: ParsedFormText;
  choices: readonly { key: string; kind: string; ru: string; en: string }[];
  ru: boolean;
};

// Outside the save form. Closing this preview discards the trial response.
export function S4DraftPreview({ parts, choices, ru }: Props) {
  const name = useId();
  const [selected, choose] = useState("");
  const [other, write] = useState("");
  const [accepted, accept] = useState(false);
  const answer = choices.find(c => c.key === selected);
  const complete = Object.values(parts).every(t => t.trim()) && choices.length >= 2 &&
    choices.every(c => (ru ? c.ru : c.en).trim());
  const text = other.normalize("NFC").trim();
  const valid = answer && (answer.kind !== "OTHER" || (text &&
    scalarLength(text) <= MAX_OTHER_TEXT_SCALARS && !containsHtmlOrForbiddenControl(text)));
  return <section data-s4r6="" className="r3-card s4-preview stack-sm" data-testid="s4-trial">
    <small>{ru ? "Пробный ответ не сохраняется и не отправляется." : "Trial answers are neither saved nor sent."}</small>
    {!complete && <p role="status">{ru ? "Заполните текст и варианты на этом языке." : "Complete the text and choices in this language."}</p>}
    <h2>{parts.heading}</h2>
    <p>{parts.intro}</p>
    <p>{parts.rules_body}</p>
    <fieldset>
      <legend>{parts.question} · {ru ? "Один обязательный ответ" : "One answer required"}</legend>
      <div className="s4r6-list s4r6-options">{choices.map(c => <label key={c.key}>
        <input type="radio" name={name} checked={selected === c.key} required
          onChange={() => { choose(c.key); write(""); }} />
        {ru ? c.ru : c.en}
      </label>)}</div>
      {answer?.kind === "OTHER" && <>
        <textarea required className="field-input" value={other} aria-label={ru ? "Свой ответ" : "Your answer"}
          onChange={e => write(e.currentTarget.value)} />
        <small>{scalarLength(text)} / {MAX_OTHER_TEXT_SCALARS}</small>
      </>}
    </fieldset>
    <label><input type="checkbox" required checked={accepted} onChange={e => accept(e.currentTarget.checked)} />
      {ru ? "Принимаю правила" : "I accept the rules"}</label>
    <p role="status">{complete && valid && accepted ? (ru ? "Пробная анкета заполнена" : "Trial complete")
      : (ru ? "Нужны ответ и согласие с правилами" : "Answer and accept the rules to finish")}</p>
  </section>;
}
