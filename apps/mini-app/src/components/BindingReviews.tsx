import { useEffect, useState } from "react";

type BindingReview = {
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

// The review projection identifies a binding, but does not identify the bot
// or disclose the digest-bound destination of a release.
export function BindingReviews({ rows, tenant, name, en }: {
  rows: unknown;
  tenant: string;
  name: string;
  en: boolean;
}) {
  const [now, setNow] = useState(Date.now);
  const reviews = Array.isArray(rows) ? rows.filter((r): r is BindingReview => isReview(r, tenant)) : [];
  const current = reviews.filter(r => r.expiresAtMs > now);
  const next = current.reduce((deadline, r) => Math.min(deadline, r.expiresAtMs), Infinity);
  useEffect(() => {
    if (!Number.isFinite(next)) return;
    const timer = window.setTimeout(() => setNow(Date.now()), Math.min(next - Date.now(), 2147483647));
    return () => window.clearTimeout(timer);
  }, [next, now]);

  if (rows === undefined || (Array.isArray(rows) && !rows.length)) return null;
  const t = (ru: string, english: string) => en ? english : ru;
  return <section className="stack-sm" style={{ overflowWrap: "anywhere" }}>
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
        : <ul className="stack-sm">{current.map(r => {
          const release = r.command === "CR-01.binding.transfer.v1";
          const expiry = new Date(r.expiresAtMs);
          return <li key={r.approvalId}>
            <strong>{release ? t("Перенос из проекта", "Transfer from project")
              : t("Активация после переноса в проект", "Activation after transfer to project")} <bdi>{name}</bdi></strong>
            <p>{t("Привязка", "Binding")} <bdi>{r.bindingId}</bdi> · {t("Версия", "Version")} {r.version}</p>
            <p>{t("Ожидает согласования до", "Pending review until")}{" "}
              <time dateTime={expiry.toISOString()}>{expiry.toLocaleString(en ? "en-GB" : "ru-RU", { timeZoneName: "short" })}</time>
            </p>
            <p>{release
              ? t("Одобрение недоступно. В заявке нельзя проверить, какого бота и в какой проект переносят.",
                "Approval unavailable. The request does not identify the bot or the destination project.")
              : t("Одобрение недоступно. В заявке нельзя проверить, какого бота активируют.",
                "Approval unavailable. The request does not identify the bot to be activated.")}</p>
          </li>;
        })}</ul>}
  </section>;
}
