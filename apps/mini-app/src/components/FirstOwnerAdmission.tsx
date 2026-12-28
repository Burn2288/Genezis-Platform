import { useRef, useState, type FormEvent } from "react";
import { useSession } from "../state/sessionContext";

type Props = { ru: boolean; busy: boolean };

// Only consume the independent reviewer's existing admission via the native
// restricted session. Never issue a permit or start owner activation here.
export function FirstOwnerAdmission({ ru, busy }: Props) {
  const session = useSession();
  const { firstOwner, sessionId, nativeProjectSetup, bootstrapContextRef } = session;
  if (session.runtimeEnvironment !== "pilot" || !session.nativeBootstrapSession ||
      session.nativeTenantAdmitted || !sessionId || !nativeProjectSetup?.projectId || !firstOwner) return null;

  const t = (r: string, e: string) => ru ? r : e;
  if (firstOwner.phase === "ENROLLING") {
    return <p role="status">{t(
      "Сервер принял допуск. Завершите регистрацию первого фактора. Права владельца ещё не выданы.",
      "Admission accepted. Finish enrolling the first factor. Owner access has not been granted."
    )}</p>;
  }
  if (firstOwner.phase !== "CREATED") return null;
  if (!bootstrapContextRef?.trim() || bootstrapContextRef.length > 256) {
    return <p role="alert">{t("Нет подтверждённого контекста для проверки. Сверьте состояние сессии.",
      "Review context unavailable. Check the current session.")}</p>;
  }
  return <AdmissionForm key={JSON.stringify([sessionId, nativeProjectSetup.projectId, bootstrapContextRef])}
    busy={busy || session.loading} ru={ru} context={bootstrapContextRef}
    begin={admissionId => session.runFirstOwner("begin_first", { admissionId })} />;
}

function AdmissionForm({ ru, busy, context, begin }: Props & {
  context: string; begin: (id: string) => Promise<boolean>;
}) {
  const t = (r: string, e: string) => ru ? r : e;
  const [value, setValue] = useState("");
  const [status, setStatus] = useState<"idle" | "sending" | "failed" | "unknown" | "sent">("idle");
  const sending = useRef(false);
  const locked = busy || status === "sending" || status === "unknown" || status === "sent";
  const id = value.trim();
  const valid = id.length > 0 && id.length <= 128 && !/\s/.test(id);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (locked || sending.current || !valid) return;
    sending.current = true;
    setStatus("sending");
    setValue("");
    try {
      setStatus(await begin(id) ? "sent" : "failed");
    } catch {
      setStatus("unknown");
    } finally {
      sending.current = false;
    }
  }

  return <form className="stack-sm" data-testid="first-owner-admission" onSubmit={submit}>
    <h3>{t("Допуск к регистрации фактора", "Factor enrollment admission")}</h3>
    <p>{t("Передайте контекст независимому проверяющему. Введите полученный от него ID допуска для регистрации первого фактора. Активация прав владельца выполняется отдельно.",
      "Share the context with the independent reviewer. Enter the admission ID they provide to enroll the first factor. Owner activation is a separate step.")}</p>
    <label>{t("Контекст для проверяющего", "Reviewer context")}
      <input readOnly value={context} onFocus={event => event.currentTarget.select()} />
    </label>
    <label>{t("ID допуска от проверяющего", "Admission ID from reviewer")}
      <input required autoComplete="off" spellCheck={false} maxLength={128} value={value}
        aria-invalid={!!value && !valid} aria-describedby={value && !valid ? "r6-admission-error" : undefined}
        disabled={locked} onChange={event => { setValue(event.target.value); setStatus("idle"); }} />
    </label>
    {!!value && !valid && <small id="r6-admission-error" role="alert">{t(
      "Введите ID без пробелов между символами.", "Enter the ID without spaces between characters.")}</small>}
    {status === "failed" && <p role="alert">{t("Начало регистрации не подтверждено. Проверьте ID и состояние сессии.",
      "Enrollment was not confirmed. Check the ID and session status.")}</p>}
    {status === "unknown" && <p role="alert">{t("Результат неизвестен. Проверьте состояние на сервере перед повтором.",
      "Outcome unknown. Check server status before retrying.")}</p>}
    <button type="submit" className="btn btn-primary touch-target" disabled={locked || !valid}>
      {status === "sending" ? t("Проверяем допуск…", "Checking admission…")
        : t("Начать регистрацию фактора", "Begin factor enrollment")}
    </button>
  </form>;
}
