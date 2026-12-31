import { useEffect, useRef, useState } from "react";
import { confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { ftRequest } from "../api/ftRequest";

type Props = {
  variant?: "access" | "support" | "safety";
  projectId: string;
  subjectId: string;
  locale: "ru" | "en";
  onChanged: () => Promise<void>;
};

const command = "FT.projects.access.v1";
type Challenge = Awaited<ReturnType<typeof confirmDevice>>;

export function LegacyAccess({ projectId, subjectId, locale, onChanged, variant = "access" }: Props) {
  if (!projectId || !subjectId) return null;
  return <Offer key={JSON.stringify([projectId, subjectId, variant])}
    variant={variant} projectId={projectId} subjectId={subjectId} locale={locale} onChanged={onChanged} />;
}

function Offer({ projectId, subjectId, locale, onChanged, variant = "access" }: Props) {
  const safety = variant === "safety";
  const support = safety || variant === "support";
  const ru = locale === "ru";
  const [version, setVersion] = useState<number>();
  const [pending, setPending] = useState<Challenge>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState("");
  const [refreshOnly, setRefreshOnly] = useState<"updated" | "unknown">();
  const current = useRef<AbortController | null>(null);
  const running = useRef(false);

  useEffect(() => {
    const controller = new AbortController();
    current.current = controller;
    const { signal } = controller;
    void ftRequest<{ available: boolean; version?: number }>("projects", {
      op: safety ? "safety_offer" : support ? "support_offer" : "access_offer", project_id: projectId,
    }, signal).then(offer => {
      if (!signal.aborted && offer.available === true && typeof offer.version === "number" &&
          Number.isSafeInteger(offer.version) && offer.version > 0) setVersion(offer.version);
    }).catch(() => { /* An unverified offer must stay hidden. */ });
    return () => {
      controller.abort();
      current.current = null;
    };
  }, [projectId, support, safety]);

  useEffect(() => {
    if (!pending || busy) return;
    const timer = window.setTimeout(() => {
      setPending(undefined);
      fail(ru ? "Время подтверждения истекло. Начните заново." : "Confirmation expired. Start again.");
    }, Math.max(0, pending.expires - Date.now()));
    return () => window.clearTimeout(timer);
  }, [pending, busy, ru]);

  async function run() {
    const signal = current.current?.signal;
    if (!signal || signal.aborted || !version || running.current) return;
    running.current = true;
    wait(true);
    fail("");
    let sent = refreshOnly === "unknown";
    let updated = refreshOnly === "updated";
    try {
      if (!refreshOnly) {
        const request = { project_id: projectId, expected_version: version,
          ...(support ? { purpose: safety ? "COMMUNITY_SAFETY" : "SUPPORT_QUEUE" } : {}) };
        if (!pending) {
          const device = await prepareDevice(subjectId, projectId);
          if (signal.aborted) return;
          const challenge = device.saved && await confirmDevice(device, command, request);
          if (signal.aborted) return;
          if (!challenge || challenge.enrolling) {
            fail(ru ? "Откройте проект в ранее привязанном браузере." : "Use the browser previously linked to this project.");
            return;
          }
          setPending(challenge);
          return;
        }
        setPending(undefined);
        const proofId = await proveDevice(pending.device, command, request,
          pending.challenge, pending.expires, () => !signal.aborted);
        if (signal.aborted) return;
        sent = true;
        const result = await ftRequest<{ updated: boolean }>("projects", {
          op: support ? "upgrade_support" : "upgrade_access", ...request, proof_id: proofId,
        }, signal);
        if (signal.aborted) return;
        if (result.updated !== true) throw Error();
        updated = true;
      }
      await onChanged();
      if (!signal.aborted) setVersion(undefined);
    } catch {
      if (signal.aborted) return;
      setPending(undefined);
      if (updated || sent) setRefreshOnly(updated ? "updated" : "unknown");
      fail(updated
        ? (ru ? "Доступ обновлён. Загрузите проект заново." : "Access updated. Reload the project.")
        : sent
          ? (ru ? "Результат неизвестен. Обновите данные проекта." : "Result unknown. Reload the project.")
          : (ru ? "Не удалось подтвердить действие. Проверьте устройство и версию проекта."
            : "Could not confirm. Check your device and project version."));
    } finally {
      running.current = false;
      if (!signal.aborted) wait(false);
    }
  }

  if (!version) return null;
  return <section className="at-box stack-sm">
    {!refreshOnly && <p>{safety ? (ru
      ? "Подтвердите доступ владельца к модерации, ограничениям и настройке защиты этого проекта. Автоматические наказания не включатся."
      : "Confirm owner access to moderation, restrictions and protection settings for this project. This does not enable automatic penalties.") : support
      ? (ru
        ? "Как владелец проекта вы сможете просматривать обращения участников и выполнять действия в пределах выданных вам прав."
        : "As project owner, you will be able to view member tickets and act within your granted permissions.")
      : ru
      ? "Обновление откроет только очередь заявок, принятие решений и управление доступами. Закрытые ответы останутся скрыты."
      : "This enables only the application queue, decisions and access management. Private answers stay hidden."}</p>}
    {error && <p role="alert">{error}</p>}
    <button type="button" disabled={busy} onClick={() => void run()}>
      {busy ? (ru ? "Проверяем…" : "Checking…")
        : refreshOnly ? (ru ? "Обновить данные проекта" : "Reload project")
        : pending ? (ru ? "Подтвердить на устройстве" : "Confirm on device")
        : safety ? (ru ? "Подключить модерацию и защиту" : "Enable moderation and protection")
        : support ? (ru ? "Открыть доступ к обращениям" : "Enable ticket access")
        : (ru ? "Обновить доступ проекта" : "Update project access")}
    </button>
    {pending && <button type="button" disabled={busy} onClick={() => setPending(undefined)}>
      {ru ? "Отмена" : "Cancel"}
    </button>}
  </section>;
}
