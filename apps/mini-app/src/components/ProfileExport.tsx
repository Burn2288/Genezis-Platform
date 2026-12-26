import { useLayoutEffect, useEffect, useRef, useState } from "react";
import { sessionFetch } from "../api/sessionBoundary";
import { useSession } from "../state/sessionContext";
import { getCsrfToken, newIdempotencyKey, newRequestId } from "../api/client";

class ExportQuotaExceeded extends Error {}

const path = "/v2/exports/download";
const states = {
  QUEUED: ["В очереди", "Queued"],
  READY: ["Архив готов", "Archive ready"],
  FAILED: ["Не удалось подготовить архив", "Archive preparation failed"],
  EXPIRED: ["Срок хранения истёк", "Archive expired"],
};
type Status = { export_id: string; version: number; state: keyof typeof states;
  download_available?: boolean; artifact_expires_at?: string };
type Receipt = { version: number; export_id: string; download_receipt_id: string; expires_at: string;
  redeem_path: string; state: string };
const id = (v: unknown): v is string => typeof v === "string" && /^[a-zA-Z0-9_:.\-]{1,128}$/.test(v);

type Selection = { job: string; period?: { from: string; to: string } };
type Permission = Pick<Receipt, "export_id" | "download_receipt_id"> & { expires_at?: string };

function readSelection(key: string): Selection {
  try {
    const raw = sessionStorage.getItem(key);
    if (id(raw)) return { job: raw }; // Older tabs stored only the selector.
    if (raw) {
      const { job, period } = JSON.parse(raw);
      const day = (v: unknown): v is string => typeof v === "string" && /^\d{4}-\d{2}-\d{2}$/.test(v) &&
        Number.isFinite(Date.parse(v)) && new Date(v).toISOString().slice(0, 10) === v;
      if (id(job)) {
        if (day(period?.from) && day(period?.to) && period.from <= period.to) {
          return { job, period: { from: period.from, to: period.to } };
        }
        return { job };
      }
    }
  } catch { /* Tab storage may be unavailable. */ }
  return { job: "" };
}

async function exportContract<T>(action: "request" | "read" | "download.issue", body: object, signal: AbortSignal) {
  const csrf = getCsrfToken();
  if (!csrf) throw Error();
  const response = await sessionFetch(`/v2/contracts/CR-13.export.${action}.v1`, {
    method: "POST", credentials: "same-origin", mode: "same-origin", redirect: "error",
    cache: "no-store", signal: AbortSignal.any([signal, AbortSignal.timeout(15000)]),
    headers: { "Content-Type": "application/json", "X-Contract-Manifest": "2",
      "X-Contract-Version": "1", "X-CSRF-Token": csrf },
    body: JSON.stringify(body),
  });
  if (action === "request" && response.status === 403) {
    const denied = await response.json();
    if (denied?.code === "QUOTA_EXCEEDED") throw new ExportQuotaExceeded();
    throw Error();
  }
  if (!response.ok) throw Error();
  const envelope = await response.json();
  if (!envelope?.result || envelope.error || typeof envelope.correlation_id !== "string" ||
      !envelope.correlation_id.trim()) throw Error();
  return envelope as { request_id: string; result: T };
}

type Props = { tenant: string; subject: string; ru: boolean; recent?: unknown };

export function ProfileExport(props: Props) {
  const session = useSession();
  if (!session.authenticated || session.subjectId !== props.subject) return null;
  return <ExportForm key={JSON.stringify([session.sessionKey, props.tenant, props.subject])} {...props} />;
}

const filename = "genezis-export.zip";
type SavePicker = (options: { suggestedName: string }) => Promise<{
  createWritable(): Promise<WritableStream<Blob> & { write(data: Blob): Promise<void> }>;
}>;

function LocalZip({ archive, until, ru, discard }: {
  archive: { current: Blob | null }; until: number; ru: boolean; discard: () => void;
}) {
  const picker = (window as Window & { showSaveFilePicker?: SavePicker }).showSaveFilePicker;
  const [fallback, setFallback] = useState(typeof picker !== "function");
  const [url, setUrl] = useState("");
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState("");
  const live = useRef(false);
  const writer = useRef<WritableStream<Blob> | null>(null);
  const valid = () => live.current && Date.now() < until && archive.current !== null;
  const label = ru ? "Сохранить ZIP" : "Save ZIP";

  useLayoutEffect(() => {
    live.current = true;
    const timer = window.setTimeout(discard, Math.max(0, until - Date.now()));
    window.addEventListener("pagehide", discard);
    return () => {
      live.current = false;
      clearTimeout(timer);
      window.removeEventListener("pagehide", discard);
      void writer.current?.abort().catch(() => {});
    };
  }, [until]);

  useLayoutEffect(() => {
    if (!fallback || !archive.current) return;
    let href: string;
    try {
      href = URL.createObjectURL(archive.current);
    } catch {
      setNotice(ru ? "Этот клиент не поддерживает сохранение ZIP." : "This client cannot save the ZIP.");
      return;
    }
    setUrl(href);
    return () => URL.revokeObjectURL(href);
  }, [fallback, ru]);

  async function save() {
    if (!valid() || saving || !picker) return;
    setSaving(true);
    setNotice("");
    try {
      const handle = await picker.call(window, { suggestedName: filename });
      if (!valid()) return;
      const stream = await handle.createWritable();
      if (!valid() || !archive.current) return await stream.abort();
      writer.current = stream;
      await stream.write(archive.current);
      if (!valid()) return await stream.abort();
      await stream.close();
      if (valid()) setNotice(ru ? "ZIP сохранён." : "ZIP saved.");
    } catch (error) {
      await writer.current?.abort().catch(() => {});
      if (!valid()) return;
      if (error instanceof DOMException && error.name === "AbortError") {
        setNotice(ru ? "Сохранение отменено. Можно повторить." : "Save cancelled. You can retry.");
      } else {
        if (!writer.current) setFallback(true);
        setNotice(ru ? "Сохранение не подтверждено. Попробуйте ещё раз." : "Save not confirmed. Try again.");
      }
    } finally {
      writer.current = null;
      if (valid()) setSaving(false);
    }
  }

  return <>
    <p>{ru ? "ZIP получен. Сохраните его до " : "ZIP received. Save it by "}
      {new Date(until).toLocaleTimeString(ru ? "ru" : "en")}
      {ru ? ", пока профиль открыт." : " while the profile is open."}</p>
    {fallback ? <>
      {url && <a className="self-action" href={url} download={filename}
        onClick={event => { if (!valid()) event.preventDefault(); }}>{label}</a>}
      <small>{ru ? "Telegram может блокировать загрузку. Проверьте папку загрузок. Приложение не может подтвердить сохранение."
        : "Telegram may block downloads. Check your downloads folder. The app cannot confirm the save."}</small>
    </> : <button type="button" className="self-action" disabled={saving} onClick={save}>{label}</button>}
    {notice && <p role="status">{notice}</p>}
  </>;
}

function ExportForm({ tenant, subject, ru, recent }: Props) {
  const t = (a: string, b: string) => ru ? a : b;
  const scope = { kind: "TENANT", tenant_id: tenant };
  // Tab-local request metadata only. Never persist a server response or a permission.
  const key = JSON.stringify(["profile-export", tenant, subject]);
  const [{ job, period }, setSelection] = useState<Selection>(() => {
    const tab = readSelection(key);
    if (tab.job || !recent || typeof recent !== "object") return tab;
    const { export_id, from, to } = recent as Record<string, unknown>;
    if (!id(export_id) || typeof from !== "string" || typeof to !== "string" ||
        !from.endsWith("Z") || !to.endsWith("Z") || !(Date.parse(from) <= Date.parse(to))) return tab;
    return { job: export_id, period: { from: from.slice(0, 10), to: to.slice(0, 10) } };
  });
  const [choosingPeriod, setChoosingPeriod] = useState(false);
  const [status, setStatus] = useState<Status>();
  const [receipt, setReceipt] = useState<Permission>();
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const archive = useRef<Blob | null>(null);
  const [saveUntil, setSaveUntil] = useState<number>();
  function discard() {
    archive.current = null;
    setSaveUntil(undefined);
  }
  const active = useRef<AbortController | null>(null);
  const retry = useRef(new Map<string, string>());
  // The parent remounts this form on account, session or project changes.
  useLayoutEffect(() => {
    if (job) void run("read");
    return () => {
      archive.current = null;
      active.current?.abort();
      active.current = null;
    };
  }, []);
  useEffect(() => {
    if (!receipt?.expires_at) return;
    const timer = window.setTimeout(() => setReceipt(undefined), Math.max(0, Date.parse(receipt.expires_at) - Date.now()));
    return () => clearTimeout(timer);
  }, [receipt]);

  useEffect(() => {
    if (status?.state !== "READY" || !status.artifact_expires_at) return;
    const timer = window.setTimeout(() => {
      setReceipt(undefined);
      setStatus(undefined);
      setMessage(t("Срок хранения архива истёк. Проверьте статус.", "Archive deadline reached. Check status."));
    }, Math.max(0, Date.parse(status.artifact_expires_at) - Date.now()));
    return () => clearTimeout(timer);
  }, [status, ru]);

  async function run(action: "request" | "read" | "issue" | "download") {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    const { signal } = controller;
    setMessage("");
    setBusy(true);
    setReceipt(undefined);
    try {
      if (action === "download") {
        const csrf = getCsrfToken();
        if (!receipt || receipt.export_id !== job || !csrf ||
            status?.state !== "READY" || status.download_available !== true ||
            !(Date.parse(status.artifact_expires_at ?? "") > Date.now()) ||
            (receipt.expires_at && !(Date.parse(receipt.expires_at) > Date.now()))) throw Error();
        const response = await sessionFetch(path, {
          method: "POST", credentials: "same-origin", mode: "same-origin", redirect: "error",
          cache: "no-store", signal, headers: { "Content-Type": "application/json", "X-CSRF-Token": csrf },
          body: JSON.stringify({ download_receipt_id: receipt.download_receipt_id }),
        });
        const length = Number(response.headers.get("Content-Length"));
        if (response.status !== 200 || !response.headers.get("Cache-Control")?.includes("no-store") ||
            response.headers.get("Content-Type") !== "application/zip" ||
            response.headers.get("Content-Disposition") !== 'attachment; filename="genezis-export.zip"' ||
            !Number.isSafeInteger(length) || length < 1 || length > 67108864) throw Error();
        const blob = await response.blob();
        if (signal.aborted || blob.size !== length) throw Error();
        const now = Date.now();
        const until = Math.min(Date.parse(status.artifact_expires_at ?? ""), now + 300_000);
        if (!(until > now)) return;
        archive.current = blob;
        setSaveUntil(until);
        return;
      }
      const request_id = newRequestId("export");
      const input = action === "request"
        ? { from: from + "T00:00:00Z", to: to + "T23:59:59Z" } : { export_id: job };
      const mutation = action !== "read";
      const expected_version = action === "request" ? 1 : status?.version;
      const fingerprint = JSON.stringify([action, input, expected_version]);
      if (mutation && !retry.current.has(fingerprint)) retry.current.set(fingerprint, newIdempotencyKey("export"));
      const body = { request_id, scope, input,
        ...(mutation ? { expected_version, idempotency_key: retry.current.get(fingerprint) } : {}) };
      if (action === "issue") {
        if (status?.download_available !== true || status.state !== "READY" || status.export_id !== job ||
            !(Date.parse(status.artifact_expires_at ?? "") > Date.now())) throw Error();
        const response = await exportContract<Receipt>("download.issue", body, signal);
        if (signal.aborted) return;
        const r = response.result;
        if (response.request_id !== request_id || r.export_id !== job || r.state !== "ISSUED" || r.version !== 1 ||
            Date.parse(r.expires_at) > Date.parse(status.artifact_expires_at ?? "") ||
            r.redeem_path !== path || !id(r.download_receipt_id) || !(Date.parse(r.expires_at) > Date.now())) throw Error();
        setReceipt({ export_id: job, download_receipt_id: r.download_receipt_id, expires_at: r.expires_at });
      } else {
        setStatus(undefined);
        const response = await exportContract<Status & { download_receipt_id?: unknown }>(action, body, signal);
        if (signal.aborted) return;
        const s = response.result;
        if (response.request_id !== request_id || !id(s.export_id) || !Object.hasOwn(states, s.state) ||
            !Number.isSafeInteger(s.version) || s.version < 1 ||
            (action === "read" ? s.export_id !== job : s.state !== "QUEUED" || s.version !== 1) ||
            (s.state === "READY" && !(Date.parse(s.artifact_expires_at ?? "") > Date.now()))) throw Error();
        if (action === "request") {
          const selection = { job: s.export_id, period: { from, to } };
          setSelection(selection);
          try { sessionStorage.setItem(key, JSON.stringify(selection)); }
          catch {
            setMessage(t("Не удалось запомнить запрос в этой вкладке. Оставайтесь в профиле до скачивания.",
              "This tab could not remember the request. Stay in the profile until you download the archive."));
          }
        } else if (s.state === "READY" && s.download_available === true && id(s.download_receipt_id)) {
          // READ only returns a live permission for this session. Its deadline is not
          // the archive deadline. Redemption checks expiry and single use again.
          setReceipt({ export_id: job, download_receipt_id: s.download_receipt_id });
        }
        setChoosingPeriod(false);
        setStatus({ export_id: s.export_id, version: s.version, state: s.state,
          download_available: s.download_available, artifact_expires_at: s.artifact_expires_at });
      }
      retry.current.delete(fingerprint);
    } catch (error) {
      if (signal.aborted) return;
      if (error instanceof ExportQuotaExceeded) {
        setMessage(t(
          "Дневной лимит экспорта проекта исчерпан. Он обновляется в 00:00 UTC. Ранее заказанный экспорт можно проверить и скачать, пока архив доступен.",
          "The project’s daily export limit has been reached. It resets at 00:00 UTC. You can still check an earlier export and download it while the archive is available.",
        ));
        return;
      }
      setMessage(action === "download"
        ? t("Запросите новое разрешение на скачивание.", "Request a new download permission.")
        : t("Операция не подтверждена. Проверьте доступ и повторите попытку.", "Unconfirmed. Check access and retry."));
    } finally {
      if (!signal.aborted) setBusy(false);
      if (active.current === controller) active.current = null;
    }
  }

  return <section className="card stack-sm" data-testid="profile-export">
    <h2>{t("Экспорт данных проекта", "Project data export")}</h2>
    <p>{t("Архив включает разрешённые ответы на анкеты выбранного проекта за период по UTC.",
      "The archive includes permitted form submissions for the selected project during the UTC date range.")}</p>
    {!job || choosingPeriod ? <form className="stack-sm" onSubmit={event => { event.preventDefault(); void run("request"); }}>
      <label>{t("С", "From")}<input type="date" required disabled={busy} value={from} max={to || undefined}
        onChange={event => setFrom(event.target.value)} /></label>
      <label>{t("По", "Through")}<input type="date" required disabled={busy} value={to} min={from || undefined}
        onChange={event => setTo(event.target.value)} /></label>
      <button className="self-action" disabled={busy || !from || !to || from > to}>{t("Запросить экспорт", "Request export")}</button>
      {job && <button type="button" className="btn-ghost" disabled={busy} onClick={() => {
        setChoosingPeriod(false);
        setMessage("");
        void run("read");
      }}>{t("Проверить предыдущий экспорт", "Check previous export")}</button>}
    </form> : <>
      {busy && !status && <p role="status">{t("Проверяем готовность архива…", "Checking archive status…")}</p>}
      {status && period && <p>{t("Запрошенный период", "Requested period")} (UTC) · {period.from} — {period.to}</p>}
      {status && <strong role="status">{states[status.state][ru ? 0 : 1]}</strong>}
      {status?.state === "READY" && status.artifact_expires_at &&
        <small>{t("Архив доступен до ", "Archive available until ")}
          {new Date(status.artifact_expires_at).toLocaleString(ru ? "ru" : "en")}</small>}
      {saveUntil !== undefined ?
        <LocalZip archive={archive} until={saveUntil} ru={ru} discard={discard} /> : <>
        <button type="button" className="btn-secondary" disabled={busy || !!receipt?.expires_at} onClick={() => void run("read")}>{t("Проверить готовность", "Check status")}</button>
        {receipt ? <>
          {receipt.expires_at ? <small>{t("Одноразовое разрешение действует до ", "Single-use permission expires ")}{new Date(receipt.expires_at).toLocaleString(ru ? "ru" : "en")}</small>
            : <small>{t("Есть одноразовое разрешение. Скачайте архив сейчас.", "A single-use permission is available. Download now.")}</small>}
          <button className="self-action" disabled={busy} onClick={() => void run("download")}>{t("Скачать ZIP", "Download ZIP")}</button>
        </> : status?.state === "READY" && status.download_available === true && <>
          <small>{t("Получите одноразовое разрешение, затем нажмите «Скачать ZIP».",
            "Get single-use permission, then select Download ZIP.")}</small>
          <button className="self-action" disabled={busy} onClick={() => void run("issue")}>{t("Получить разрешение на скачивание", "Get download permission")}</button>
        </>}
        {status?.state === "READY" && status.download_available !== true &&
          <small>{t("Скачивание пока недоступно. Проверьте готовность позже.", "Download unavailable. Check again later.")}</small>}
      </>}
      <button className="btn-ghost" disabled={busy} onClick={() => {
        discard(); setStatus(undefined); setReceipt(undefined); setMessage(""); setChoosingPeriod(true);
      }}>{t("Выбрать другой период", "Choose another period")}</button>
    </>}
    {message && <p role="status">{message}</p>}
  </section>;
}
