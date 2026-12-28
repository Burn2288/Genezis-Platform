import "../components/S4R6.css";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { ftRequest } from "../api/ftRequest";

type Observation = { status: "PRESENT" | "ABSENT"; checked_at: number };

function fresh(value: Observation | null, now: number) {
  if (!value || (value.status !== "PRESENT" && value.status !== "ABSENT") ||
      !Number.isSafeInteger(value.checked_at) || value.checked_at * 1000 > now + 3000 ||
      now >= (value.checked_at + 300) * 1000) return null;
  // A slightly ahead server clock must not extend the five-minute display window.
  return value.checked_at * 1000 > now
    ? { ...value, checked_at: Math.floor(now / 1000) }
    : value;
}

export function MembershipCheck({ project_id, submission_id, version, en, busy, resource, checked, onChecked, openConnection }: {
  project_id: string;
  submission_id: string;
  version: number;
  en: boolean;
  busy?: boolean;
  resource?: string;
  checked?: Observation | null;
  onChecked?: (result: Observation | null) => void;
  openConnection?: () => void;
}) {
  const pending = useRef<AbortController | null>(null);
  const [result, setResult] = useState(() => fresh(checked ?? null, Date.now()));
  const [phase, setPhase] = useState<"CHECKING" | "UNAVAILABLE" | "IDLE">("IDLE");
  useLayoutEffect(() => () => pending.current?.abort(), []);
  useEffect(() => {
    if (!result) return;
    const expires = (result.checked_at + 300) * 1000;
    const timer = window.setTimeout(() => setResult(null), Math.max(0, expires - Date.now()));
    return () => window.clearTimeout(timer);
  }, [result]);

  async function check() {
    if (busy || pending.current) return;
    const controller = new AbortController();
    pending.current = controller;
    const { signal } = controller;
    setResult(null);
    setPhase("CHECKING");
    try {
      const response = await ftRequest<{ status: Observation["status"]; checked_at?: number }>("commands", {
        op: "check_applicant_membership", project_id, submission_id, expected_version: version,
      }, signal);
      if (signal.aborted) return;
      const now = Date.now();
      const value = fresh({ status: response.status, checked_at: response.checked_at ?? Math.floor(now / 1000) }, now);
      if (!value) throw Error();
      setResult(value);
      setPhase("IDLE");
      onChecked?.(value);
    } catch {
      if (!signal.aborted) {
        setPhase("UNAVAILABLE");
        onChecked?.(null);
      }
    } finally {
      pending.current = null;
    }
  }

  const current = fresh(result, Date.now());
  const message = {
    CHECKING: en ? "Checking membership…" : "Проверяем вступление…",
    PRESENT: en ? "In the group" : "Состоит в группе",
    ABSENT: en ? "Not in the group" : "Не состоит в группе",
    IDLE: en ? "No check in the last 5 minutes." : "За последние 5 минут нет результата.",
    UNAVAILABLE: en
      ? "Could not verify membership. Open the bot connection and check permissions again."
      : "Не удалось проверить вступление. Откройте подключение бота и выберите «Повторно проверить права».",
  }[current?.status ?? phase];
  return (
    <div data-s4r6="" className="s4r6-head">
      <strong>{en ? "Manual membership check" : "Ручная проверка вступления"}{resource && " · " + resource}</strong>
      <p role="status">{message}{current && " · " + new Date(current.checked_at * 1000).toLocaleTimeString(en ? "en-GB" : "ru-RU")}</p>
      <button type="button" disabled={busy || phase === "CHECKING"} onClick={() => void check()}>
        {en ? "Check membership" : "Проверить вступление"}
      </button>
      {phase === "UNAVAILABLE" && openConnection &&
        <button type="button" onClick={openConnection}>{en ? "Bot connection" : "К подключению бота"}</button>}
    </div>
  );
}
