import { useEffect, useRef, useState } from "react";
import { useSession } from "../state/sessionContext";
import { useHome } from "../state/homeContext";
import { discardDrafts } from "./sessionDraft";
import { SafeDialog } from "./SafeDialog";

export function CurrentSessionSettings({ ru, saving }: { ru: boolean; saving: boolean }) {
  const session = useSession();
  const home = useHome();
  const [confirming, setConfirming] = useState(false);
  const [ending, setEnding] = useState(false);
  const submitted = useRef(false);
  const [now, setNow] = useState(Date.now);
  const deadline = Date.parse(session.expiresAt ?? "");
  const known = Number.isFinite(deadline);

  // Refreshes can extend the deadline without replacing the current session.
  useEffect(() => {
    if (!known) return;
    let timer: number | undefined;
    function update() {
      window.clearTimeout(timer);
      const time = Date.now();
      setNow(time);
      if (time < deadline) {
        timer = window.setTimeout(update, Math.min(deadline - time + 1, 2_147_483_647));
      }
    }
    update();
    document.addEventListener("visibilitychange", update);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", update);
    };
  }, [deadline, known]);

  if (!session.operatorUI || !session.authenticated) return null;
  const available = Boolean(session.sessionId) &&
    Number.isSafeInteger(session.sessionVersion) && session.sessionVersion > 0;
  const disabled = !available || session.loading || saving || ending;
  const expired = known && now >= deadline;
  const status = ending ? (ru ? "Завершаем сеанс…" : "Signing out…")
    : session.loading ? (ru ? "Проверяем сеанс…" : "Checking session…")
    : expired ? (ru ? "Срок сеанса истёк" : "Session expired")
    : !available || session.lastError ? (ru ? "Статус не подтверждён" : "Status unconfirmed")
    : (ru ? "Сеанс активен" : "Session active");

  async function endSession() {
    if (disabled || submitted.current) return;
    submitted.current = true;
    setConfirming(false);
    setEnding(true);
    discardDrafts();
    await session.revokeSession();
    home.clearHomeCache();
  }

  return (
    <section className="card stack-sm" data-testid="current-session">
      <div className="r6-progress">
        <h2>{ru ? "Текущий сеанс" : "Current session"}</h2>
        <span role="status" className="r6-meta">{status}</span>
      </div>
      {known && !expired && (
        <p className="text-sm">
          {ru ? "Срок действия до " : "Expires "}
          <time dateTime={session.expiresAt ?? undefined}>
            {new Date(deadline).toLocaleString(ru ? "ru-RU" : "en-GB", {
              dateStyle: "short", timeStyle: "short",
            })}
          </time>
          {ru ? " по местному времени" : " local time"}
        </p>
      )}
      {!expired && <small className="r6-meta">{ru
        ? "Срок сеанса задаёт сервер. Настройка выхода при бездействии недоступна."
        : "The server sets session expiry. The inactivity timeout cannot be configured here."}</small>}
      <button type="button" className="r4-danger" disabled={disabled}
        data-testid="session-end" onClick={() => setConfirming(true)}>
        {ru ? "Завершить сеанс" : "End session"}
      </button>
      <SafeDialog open={confirming} testId="session-end-dialog" onClose={() => setConfirming(false)}
        title={ru ? "Выйти из GENEZIS?" : "Sign out of GENEZIS?"}>
        <p>{ru
          ? "Завершится только текущий сеанс. Несохранённые изменения и черновики на этом устройстве будут потеряны."
          : "Only this session will end. Unsaved changes and local drafts will be lost."}</p>
        <button type="button" className="btn btn-secondary touch-target" onClick={() => setConfirming(false)}>
          {ru ? "Отмена" : "Cancel"}
        </button>
        <button type="button" className="btn btn-danger touch-target" disabled={disabled}
          data-testid="session-end-confirm" onClick={() => void endSession()}>
          {ru ? "Выйти" : "Sign out"}
        </button>
      </SafeDialog>
    </section>
  );
}
