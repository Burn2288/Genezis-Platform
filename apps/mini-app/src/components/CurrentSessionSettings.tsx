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
      {!known && !session.loading && <small className="r6-meta">
        {ru ? "Срок сеанса не подтверждён" : "Session expiry is unconfirmed"}
      </small>}
      <div className="stack-xs" style={{
        borderTop:"1px solid var(--r6-line, #30343d)",
        paddingTop:12,minWidth:0,gap:8,
      }}>
        <strong style={{fontSize:14,fontWeight:550}}>
          {ru ? "Выход при бездействии" : "Sign out after inactivity"}
        </strong>
        <div role="group" aria-disabled="true"
          aria-label={ru ? "Длительность бездействия" : "Inactivity duration"}
          style={{
            display:"grid",gridTemplateColumns:"44px minmax(0,1fr) 44px",
            alignItems:"center",gap:8,minWidth:0,
            padding:4,borderRadius:12,
            background:"var(--r6-soft, var(--r3-soft, #24262e))",
          }}>
          <button type="button" disabled
            aria-label={ru ? "Уменьшить длительность" : "Decrease duration"}
            style={{
              width:44,minHeight:44,padding:0,border:0,borderRadius:10,
              background:"transparent",color:"var(--r6-muted,#adb5c3)",
              fontSize:20,fontWeight:500,cursor:"default",
            }}>−</button>
          <span style={{
            minWidth:0,textAlign:"center",fontSize:13,
            color:"var(--r6-muted,#adb5c3)",overflowWrap:"anywhere",
          }}>
            {ru ? "Недоступно" : "Unavailable"}
          </span>
          <button type="button" disabled
            aria-label={ru ? "Увеличить длительность" : "Increase duration"}
            style={{
              width:44,minHeight:44,padding:0,border:0,borderRadius:10,
              background:"transparent",color:"var(--r6-muted,#adb5c3)",
              fontSize:20,fontWeight:500,cursor:"default",
            }}>+</button>
        </div>
        <small className="r6-meta">
          {ru ? "Личный таймер пока недоступен. Срок сеанса задаёт сервер."
            : "A personal timer is unavailable. The server sets session expiry."}
        </small>
      </div>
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
