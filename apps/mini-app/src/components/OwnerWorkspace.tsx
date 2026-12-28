import { useLayoutEffect, useRef, useState } from "react";
import { BindingReviews } from "./BindingReviews";
import { ftRequest } from "../api/ftRequest";
import { offer, eligible, type OwnerGrant } from "../api/ownerTransfer";
import { OwnerTransferFlow, type PendingOwnerApproval, type RevocableOwnerApproval } from "./OwnerTransferFlow";

type Options = {
  binding_reviews?: unknown;
  revocable?: RevocableOwnerApproval[];
  project_id: string; actor: string; grants: OwnerGrant[]; pending: PendingOwnerApproval[]; review_available: boolean;
};

export function OwnerWorkspace({ tenant, actor, name, en, onChanged, taskOnly = false, embedded = false }: {
  taskOnly?: boolean; embedded?: boolean;
  tenant: string; actor: string; name: string; en: boolean; onChanged: () => Promise<void>;
}) {
  const [data, show] = useState<Options>();
  const [busy, wait] = useState(false);
  const [revision, advance] = useState(0);
  const [notice, report] = useState("");
  const active = useRef<AbortController | null>(null);
  useLayoutEffect(() => () => active.current?.abort(), []);
  const t = (ru: string, english: string) => en ? english : ru;
  async function load(enter: boolean, message = "") {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    const { signal } = controller;
    wait(true);
    report(message);
    show(undefined);
    try {
      if (enter) {
        const opened = await ftRequest<{project_id: string}>("projects",
          { op: "owner_enter", project_id: tenant }, signal);
        if (opened.project_id !== tenant || signal.aborted) throw Error();
      }
      const result = await ftRequest<Options>("projects", { op: "owner_options", project_id: tenant }, signal);
      if (signal.aborted || result.project_id !== tenant || result.actor !== actor ||
          typeof result.review_available !== "boolean" || !Array.isArray(result.pending) || !Array.isArray(result.grants) ||
          (result.revocable !== undefined && (!Array.isArray(result.revocable) ||
            result.revocable.some(p => p.tenant !== tenant || p.reviewer !== actor))) ||
          (!result.review_available && (result.pending.length || result.grants.length || result.revocable?.length)) ||
          result.pending.some(p => p.tenant !== tenant || p.reviewer !== actor) ||
          result.grants.some(g => g.tenant !== tenant || g.actor !== actor || !eligible(g))) throw Error();
      show({ ...result, grants: result.grants.map(g => ({ ...g, projectName: name })) });
      advance(n => n + 1);
    } catch {
      if (!signal.aborted) report([message, t("Не удалось проверить доступ. Откройте проект заново.",
        "Could not verify access. Reopen this project.")].filter(Boolean).join(" "));
    } finally {
      active.current = null;
      if (!signal.aborted) wait(false);
    }
  }
  const unknown = t("Не удалось подтвердить результат. Откройте проект заново и проверьте статус передачи перед повтором.",
    "Outcome unknown. Reopen the project and check the transfer status before retrying.");
  const body = <section className="r4-card r4-form s3-scope">
    <p className="r4-hint">{taskOnly ? t("Проверьте запросы, адресованные вам.", "Review requests addressed to you.")
      : t("Предложение → Независимое согласование → Принятие новым владельцем",
          "Offer → Independent approval → Acceptance by the new owner")}</p>
    {!data && <button type="button" disabled={busy} onClick={() => void load(true)}>
      {busy ? t("Проверяем…", "Checking…") : t("Открыть раздел передачи", "Open transfer workspace")}
    </button>}
    {notice && <p role="status">{notice}</p>}
    {data && <>
      {data.review_available && <BindingReviews key={revision} rows={data.binding_reviews}
        tenant={tenant} actor={actor} name={name} en={en}
        onDecision={approved => void load(false, approved
          ? t("Заявка по привязке бота одобрена.", "Bot binding request approved.")
          : t("Не удалось подтвердить одобрение привязки бота. Проверьте заявки перед повтором.",
            "Bot binding approval is unconfirmed. Check the requests before trying again."))} />}
      <h3>{t("Передача владения проектом", "Project ownership transfer")}</h3>
      {!data.review_available && <p>{t("Независимое согласование пока недоступно. Передача закрыта.",
        "Independent review is unavailable. Transfers are disabled.")}</p>}
      {data.review_available && !data.pending.length && !data.revocable?.length && !data.grants.some(g => !taskOnly || g.command !== offer) && !notice &&
        <p>{t("Нет доступных действий или заявок по передаче владения.", "No ownership actions or requests are available.")}</p>}
      <OwnerTransferFlow tenant={tenant} actor={actor} grants={taskOnly ? data.grants.filter(g => g.command !== offer) : data.grants} revision={revision}
        pending={data.pending} revocable={data.revocable} en={en}
        onReview={result => void load(false, result === "REVOKED"
          ? t("Ваше одобрение отозвано.", "Your approval was revoked.")
          : result === "APPROVED"
          ? t("Передача согласована. Инициатор может проверить статус.", "Approved. The initiator can check the status.")
          : t("Результат не подтверждён. Проверьте список заявок.", "Outcome unknown. Check the requests."))}
        finish={result => {
          if (result === "COMPLETED") {
            show(undefined);
            report(t("Владелец изменён. Откройте проект заново.", "Owner changed. Reopen the project."));
            void onChanged().catch(() => report(unknown));
          } else void load(false, result === "unknown" ? unknown :
            t("Предложение отправлено. До принятия владелец не изменится.", "Offer sent. Ownership stays unchanged until acceptance."));
        }} />
      <button className="r4-secondary" type="button" onClick={() => void load(false)}>{t("Обновить заявки", "Refresh requests")}</button>
    </>}
  </section>;
  return embedded ? body : <details className="r4-card">
    <summary>{t("Мои согласования и входящие передачи", "My reviews and incoming transfers")}</summary>
    {body}
  </details>;
}
