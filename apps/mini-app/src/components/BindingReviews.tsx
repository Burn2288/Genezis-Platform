import { useEffect, useRef, useState, type FormEvent } from "react";

import { callContract, newRequestId } from "../api/client";
import { ftRequest } from "../api/ftRequest";

type BindingReview = {
  botId?: string;
  sourceTenant?: string;
  destinationTenant?: string;
  command: "CR-01.binding.transfer.v1" | "CR-01.binding.activate.v1";
  state: "PENDING";
  tenant: string;
  bindingId: string;
  version: number;
  approvalId: string;
  intentId: string;
  expiresAtMs: number;
};

function isReview(value: unknown, tenant: string): value is BindingReview {
  if (!value || typeof value !== "object") return false;
  const r = value as Partial<BindingReview>;
  return r.tenant === tenant && r.state === "PENDING" &&
    (r.command === "CR-01.binding.transfer.v1" || r.command === "CR-01.binding.activate.v1") &&
    [r.bindingId, r.approvalId, r.intentId].every(id =>
      typeof id === "string" && id.trim().length > 0 && id.length <= 128) &&
    typeof r.version === "number" && Number.isSafeInteger(r.version) && r.version > 0 &&
    typeof r.expiresAtMs === "number" && Number.isSafeInteger(r.expiresAtMs) &&
    r.expiresAtMs > 0 && r.expiresAtMs <= 8640000000000000;
}

type Target = BindingReview & { botId: string; sourceTenant: string; destinationTenant: string };
type Decision = { actor: string; en: boolean; onDecision: (approved: boolean) => void };

function hasTarget(r: BindingReview): r is Target {
  const project = (id: unknown): id is string =>
    typeof id === "string" && /^[a-zA-Z0-9_.:-]{1,128}$/.test(id);
  return typeof r.botId === "string" && /^[1-9][0-9]{0,19}$/.test(r.botId) &&
    project(r.sourceTenant) && project(r.destinationTenant) && r.sourceTenant !== r.destinationTenant &&
    (r.command === "CR-01.binding.transfer.v1" ? r.sourceTenant : r.destinationTenant) === r.tenant;
}

export function BindingReviews({ rows, tenant, name, actor, en, onDecision }: Decision & {
  rows: unknown;
  tenant: string;
  name: string;
}) {
  const [now, setNow] = useState(Date.now);
  const reviews = Array.isArray(rows) ? rows.filter((r): r is BindingReview => isReview(r, tenant)) : [];
  const current = reviews.filter(r => r.expiresAtMs > now);
  const next = current.reduce((deadline, r) => Math.min(deadline, r.expiresAtMs), Infinity);
  useEffect(() => {
    if (!Number.isFinite(next)) return;
    const timer = window.setTimeout(() => setNow(Date.now()), Math.min(next - Date.now(), 1000));
    return () => window.clearTimeout(timer);
  }, [next, now]);

  if (rows === undefined || (Array.isArray(rows) && !rows.length)) return null;
  const t = (ru: string, english: string) => en ? english : ru;
  return <section className="stack-sm s3-scope" style={{ overflowWrap: "anywhere" }}>
    <h3>{t("Перенос привязки бота", "Bot binding transfer")}</h3>
    <p>{t("При переносе бота владелец проекта не меняется.",
      "Transferring a bot leaves project ownership unchanged.")}</p>
    {!Array.isArray(rows) || reviews.length !== rows.length ||
      new Set(reviews.map(r => r.approvalId)).size !== reviews.length
      ? <p role="status">{t("Не удалось проверить заявки на перенос бота. Обновите заявки.",
        "Could not verify bot transfers. Refresh the requests.")}</p>
      : !current.length
        ? <p role="status">{t("Срок согласования истёк. Обновите заявки.",
          "The review period has expired. Refresh the requests.")}</p>
        : <ul className="s3-register">{current.map(r => {
          const release = r.command === "CR-01.binding.transfer.v1";
          const expiry = new Date(r.expiresAtMs);
          return <li key={JSON.stringify(r)}>
            <strong>{release ? t("Перенос из проекта", "Transfer from project")
              : t("Активация после переноса в проект", "Activation after transfer to project")} <bdi>{name}</bdi></strong>
            <p>{t("Привязка", "Binding")} <bdi>{r.bindingId}</bdi> · {t("Версия", "Version")} {r.version}</p>
            <p>{t("Ожидает согласования до", "Pending review until")}{" "}
              <time dateTime={expiry.toISOString()}>{expiry.toLocaleString(en ? "en-GB" : "ru-RU", { timeZoneName: "short" })}</time>
            </p>
            {hasTarget(r) ? <>
              <p>{t("Бот", "Bot")} <bdi>{r.botId}</bdi></p>
              <p>{t("Из проекта", "From project")} <bdi>{r.sourceTenant}</bdi><br />
                {t("В проект", "To project")} <bdi>{r.destinationTenant}</bdi></p>
              <p>{t("Осталось", "Remaining")} {Math.ceil((r.expiresAtMs - now) / 1000)} {t("с", "s")}</p>
              <Approval row={r} actor={actor} en={en} onDecision={onDecision} />
            </> : <p>{t("Одобрение недоступно. Нельзя проверить бота и направление переноса. Обновите заявки.",
              "Approval unavailable. The bot and transfer direction could not be verified. Refresh requests.")}</p>}
          </li>;
        })}</ul>}
  </section>;
}

async function recheck(row: Target, actor: string, signal: AbortSignal) {
  const options = await ftRequest<{
    project_id: string; actor: string; review_available: boolean; binding_reviews: unknown;
  }>("projects", { op: "owner_options", project_id: row.tenant }, signal);
  const list = options.binding_reviews;
  if (signal.aborted || options.project_id !== row.tenant || options.actor !== actor ||
      options.review_available !== true || !Array.isArray(list)) return false;
  const matches = list.filter(item => item?.approvalId === row.approvalId);
  const fresh: unknown = matches[0];
  return matches.length === 1 && isReview(fresh, row.tenant) && hasTarget(fresh) &&
    fresh.intentId === row.intentId && fresh.command === row.command &&
    fresh.version === row.version && fresh.bindingId === row.bindingId &&
    fresh.botId === row.botId && fresh.sourceTenant === row.sourceTenant &&
    fresh.destinationTenant === row.destinationTenant &&
    fresh.expiresAtMs === row.expiresAtMs && fresh.expiresAtMs > Date.now();
}

function Approval({ row, actor, en, onDecision }: Decision & { row: Target }) {
  const [stage, setStage] = useState<"ready" | "checking" | "factor" | "sending" | "stale">("ready");
  const active = useRef<AbortController | null>(null);
  useEffect(() => () => active.current?.abort(), []);
  const release = row.command === "CR-01.binding.transfer.v1";
  const t = (ru: string, english: string) => en ? english : ru;

  async function check() {
    if (active.current || row.expiresAtMs <= Date.now()) return;
    const controller = new AbortController();
    active.current = controller;
    setStage("checking");
    const current = await recheck(row, actor, controller.signal).catch(() => false);
    if (!controller.signal.aborted) {
      active.current = null;
      setStage(current ? "factor" : "stale");
    }
  }

  async function approve(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    if (active.current || stage !== "factor" || row.expiresAtMs <= Date.now()) {
      form.reset();
      return;
    }
    const controller = new AbortController();
    active.current = controller;
    setStage("sending");
    const request_id = newRequestId();
    let approved = false;
    try {
      const response = callContract<Record<string, unknown>>("CR-14.assurance.approve.v1", {
        request_id, scope: { kind: "TENANT", tenant_id: row.tenant },
        input: { op: "approve", approval_id: row.approvalId, credential: new FormData(form).get("credential") },
      }, { mutation: true, signal: controller.signal });
      form.reset();
      const reply = await response;
      approved = reply.request_id === request_id && reply.result.approval_id === row.approvalId &&
        reply.result.state === "APPROVED" && reply.result.next_action === "PROCEED";
    } catch {
      // A failed response cannot tell us whether the approval was committed.
    }
    if (!controller.signal.aborted) onDecision(approved);
  }

  if (stage === "stale") return <p role="alert">{t("Не удалось проверить актуальность заявки. Обновите заявки.",
    "Could not verify the current request. Refresh requests.")}</p>;
  if (stage === "checking" || stage === "sending") return <p role="status">{stage === "checking"
    ? t("Проверяем заявку…", "Checking request…") : t("Отправляем решение…", "Submitting decision…")}</p>;
  if (stage === "ready") return <button type="button" onClick={check}>
    {t("Проверить заявку перед одобрением", "Check request before approval")}</button>;
  return <form className="stack-sm" onSubmit={approve}>
    <p>{release
      ? t("При переносе бот отключится от исходного проекта.", "Transfer disconnects the bot from the source project.")
      : t("После активации бот будет работать в целевом проекте.", "Activation enables the bot in the destination project.")}</p>
    <label>{t("Подтверждение фактора", "Factor credential")}
      <input type="password" name="credential" required autoComplete="off" /></label>
    <button type="submit">{release ? t("Одобрить перенос", "Approve transfer")
      : t("Одобрить активацию", "Approve activation")}</button>
    <button type="button" onClick={() => setStage("ready")}>{t("Отменить", "Cancel")}</button>
  </form>;
}
