import { useEffect, useRef, useState } from "react";
import type { Target } from "../api/ftCommands";
import { readNoticeSummary } from "../api/noticeSummary";

type Props = {
  ru: boolean;
  target: Target;
  migrationId: string;
  version: number;
  total: number;
};

type Counts = { not_requested: number; reserved: number; sent: number; unknown: number };

export function MigrationNotices({ ru, target, migrationId, version, total }: Props) {
  const [state, setState] = useState<"idle" | "loading" | "error" | Counts>("idle");
  const pending = useRef<AbortController | null>(null);
  useEffect(() => () => pending.current?.abort(), []);

  async function load() {
    if (pending.current) return;
    const controller = new AbortController();
    pending.current = controller;
    setState("loading");
    try {
      const result = await readNoticeSummary(target, migrationId, version, total, controller.signal);
      if (controller.signal.aborted) return;
      const { not_requested, reserved, sent, unknown } = result;
      if (![not_requested, reserved, sent, unknown].every(n => Number.isSafeInteger(n) && n >= 0) ||
          not_requested + reserved + sent + unknown !== total) {
        setState("error");
        return;
      }
      setState({ not_requested, reserved, sent, unknown });
    } catch {
      if (!controller.signal.aborted) setState("error");
    } finally {
      pending.current = null;
    }
  }

  return <section className="stack-xs" data-testid="migration-notices">
    <button type="button" className="btn" disabled={state === "loading"} onClick={load}>
      {state === "idle" ? (ru ? "Показать отправку инструкций" : "Show instruction sending status")
        : state === "loading" ? (ru ? "Загрузка…" : "Loading…")
        : (ru ? "Обновить сводку" : "Refresh summary")}
    </button>
    {state === "error" && <p role="alert">{ru
      ? "Сводка недоступна. Попробуйте обновить её позже."
      : "Summary unavailable. Try refreshing later."}</p>}
    {typeof state === "object" && <div role="status">
      <strong>{ru ? "Отправка инструкций" : "Instruction sending status"} · {ru ? "Всего" : "Total"} {total}</strong>
      <p>{ru ? "Без запроса" : "Not requested"} · {state.not_requested}
        {" · "}{ru ? "Зарезервировано" : "Reserved"} · {state.reserved}</p>
      <p>{ru ? "Отправлено" : "Sent"} · {state.sent}
        {" · "}{ru ? "Исход неизвестен" : "Outcome unknown"} · {state.unknown}</p>
      <small>{ru ? "Отправка не подтверждает доставку, прочтение или применение мер."
        : "Sending does not confirm delivery, reading or enforcement."}</small>
    </div>}
  </section>;
}
