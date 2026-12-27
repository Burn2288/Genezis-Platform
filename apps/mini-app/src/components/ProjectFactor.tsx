import { useEffect, useState } from "react";
import { activeFactors, type ActiveFactor } from "../api/personalFactors";

export function ProjectFactor({ project, en, busy }: { project: string; en: boolean; busy: boolean }) {
  const [rows, setRows] = useState<ActiveFactor[] | null>();
  const [retry, reload] = useState(0);
  useEffect(() => {
    const c = new AbortController();
    setRows(undefined);
    activeFactors(project, c.signal).then(list => {
      if (!c.signal.aborted) setRows(list);
    }, () => { if (!c.signal.aborted) setRows(null); });
    return () => c.abort();
  }, [project, retry]);
  return <>
    {rows === null ? <label>{en ? "Factor list unavailable. Enter your factor ID" : "Список недоступен. Введите идентификатор своего фактора"}
      <input disabled={busy} name="factor" maxLength={128} required autoComplete="off" /></label>
      : <label>{en ? "Confirmation factor" : "Фактор подтверждения"}
        <select name="factor" required disabled={busy} defaultValue="">
          <option disabled value="">{rows === undefined ? (en ? "Loading…" : "Загрузка…")
            : rows.length ? (en ? "Choose a factor" : "Выберите фактор") : (en ? "No active factors" : "Нет активных факторов")}</option>
          {rows?.map((f,i) => <option key={f.factor_id} value={f.factor_id}>
            {en ? "Factor" : "Фактор"} {i+1} · …{f.factor_id.slice(-4)}
          </option>)}
        </select>
      </label>}
    {rows !== undefined && !rows?.length && <button type="button" className="r4-secondary" disabled={busy}
      onClick={() => reload(n => n+1)}>{en ? "Refresh factors" : "Обновить факторы"}</button>}
  </>;
}
