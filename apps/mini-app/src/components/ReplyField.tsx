import { useId } from "react";
import { useI18n } from "../i18n";

type ReplyFieldProps = {
  internal: boolean;
  recipient: string;
  label: string;
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
  maxLength?: number;
  required?: boolean;
  testId?: string;
  name?: string;
};

/** The parent owns separate drafts and delivery commands for each audience. */
export function ReplyField({
  internal, recipient, label, value, onChange, disabled, maxLength, required, testId, name,
}: ReplyFieldProps) {
  const id = useId();
  const ru = useI18n().locale === "ru";
  return (
    <div className="r4-form" data-audience={internal ? "team" : "author"}>
      <label htmlFor={id}><strong>{label}</strong></label>
      <span id={id + "-to"} className="r4-hint" style={{color: internal ? "var(--warning)" : "var(--r3-accent)"}}>
        {internal ? (ru ? "Только для команды" : "Team only") : (ru ? "Получатель" : "Recipient")}
        {recipient && <> · <bdi>{recipient}</bdi></>}
      </span>
      <textarea key={internal ? "note" : "reply"} id={id} name={name} data-testid={testId}
        aria-describedby={id + "-to"} value={value} onChange={event => onChange(event.currentTarget.value)}
        rows={4} disabled={disabled} maxLength={maxLength} required={required} />
    </div>
  );
}
