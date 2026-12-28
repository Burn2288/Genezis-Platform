import { useEffect, useRef, useState } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { personalProjects } from "../api/ftProjects";
import { readResources } from "../api/management";
import type { BotBindingItem, ManagedResourceItem } from "../api/types";
import { useI18n } from "../i18n";
import { useSession } from "../state/sessionContext";

const command = "CR-01.binding.disconnect.v1";
function requestFor(b: BotBindingItem) {
  return {
    request_id: newRequestId("resource-off"),
    idempotency_key: newIdempotencyKey("resource-off"),
    scope: { kind: "TENANT", tenant_id: b.project_id },
    input: { binding_id: b.binding_id },
    expected_version: b.version,
  };
}

type Review = {
  request: ReturnType<typeof requestFor>;
  challenge: Awaited<ReturnType<typeof confirmDevice>>;
};
type Result = { binding_id: string; version: number; state: string; operation_id: string };

export function ResourceDisconnect({ resource, binding, refresh }: {
  resource: ManagedResourceItem;
  binding: BotBindingItem;
  refresh: () => void;
}) {
  const { subjectId, operatorUI } = useSession();
  const ru = useI18n().locale === "ru";
  const [review, setReview] = useState<Review>();
  const [busy, wait] = useState(false);
  const [error, report] = useState("");
  const [unknown, block] = useState(false);
  const live = useRef(false);
  const running = useRef(false);
  useEffect(() => {
    live.current = true;
    return () => { live.current = false; };
  }, []);
  if (!operatorUI || !subjectId || binding.binding_state !== "ACTIVE" ||
      binding.primary_resource_id !== resource.resource_id || resource.role !== "PRIMARY" ||
      resource.state !== "ACTIVE" || !Number.isSafeInteger(binding.version) || binding.version < 1) return null;

  async function submit() {
    if (!subjectId || running.current || unknown) return;
    running.current = true;
    wait(true);
    report("");
    let sent = false;
    try {
      const tenant = binding.project_id;
      const workspace = await personalProjects({ op: "list" });
      const project = workspace.projects.find(p => p.project_id === tenant);
      if (!live.current || workspace.selected_project_id !== tenant || !project || project.links_stale ||
          project.state !== "ACTIVE" || project.community_id !== resource.community_id ||
          project.connection_assurance !== "DEVICE_ED25519_V1" || project.connection_assurance_unavailable) throw Error();
      if (!review) {
        const device = await prepareDevice(subjectId, tenant);
        if (!live.current || !device.saved) throw Error();
        const request = requestFor(binding);
        const challenge = await confirmDevice(device, command, request);
        if (challenge.enrolling) throw Error();
        if (live.current) setReview({ request, challenge });
        return;
      }
      // Re-read after the server pinned the resource set to the challenge.
      const { result: { items, next_cursor } } = await readResources(tenant);
      const { challenge, request } = review;
      if (!live.current || next_cursor !== null || items.length !== 1 || items[0].resource_id !== resource.resource_id ||
          items[0].version !== resource.version || items[0].state !== "ACTIVE" ||
          items[0].role !== "PRIMARY" || items[0].community_id !== resource.community_id ||
          items[0].resource_type !== "GROUP" || Date.now() >= challenge.expires) throw Error();
      const proof = await proveDevice(challenge.device, command, request,
        challenge.challenge, challenge.expires, () => live.current);
      if (!live.current) return;
      sent = true;
      const { request_id, result } = await callContract<Result>(command,
        { ...request, security_references: { proof_id: proof } }, { mutation: true });
      if (request_id !== request.request_id || result.binding_id !== binding.binding_id ||
          result.version !== binding.version + 1 || result.state !== "DISABLED" ||
          !result.operation_id?.trim()) throw Error();
      if (live.current) refresh();
    } catch {
      if (live.current) {
        setReview(undefined);
        block(sent);
        report(sent ? (ru ? "Результат неизвестен. Обновите сведения." : "Outcome unknown. Refresh saved results.")
          : (ru ? "Проверьте устройство и обновите список ресурсов." : "Check your device and refresh resources."));
      }
    } finally {
      running.current = false;
      if (live.current) wait(false);
    }
  }
  return <div className="stack-sm s3-scope">
    {review && <p role="alert">{ru
      ? "Бот перестанет обслуживать единственную группу проекта. Владелец сохранится. Права бота в Telegram не изменятся."
      : "The bot will stop serving this project’s only group. Ownership and Telegram permissions will stay unchanged."}
      {" "}<bdi>{resource.name}</bdi> · {ru ? "Бот" : "Bot"} <bdi>{binding.bot_id}</bdi></p>}
    <button className="r4-danger" type="button" disabled={busy || unknown} onClick={() => void submit()}>
      {review ? (ru ? "Подписать отключение привязки" : "Sign binding disconnection")
        : (ru ? "Отключить бота от группы" : "Disconnect bot from group")}
    </button>
    {review && <button className="r4-secondary" type="button" disabled={busy} onClick={() => setReview(undefined)}>
      {ru ? "Отмена" : "Cancel"}</button>}
    {error && <p role="alert">{error}</p>}
  </div>;
}
