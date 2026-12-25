import { useEffect, useRef, useState } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { personalProjects } from "../api/ftProjects";
import type { ResourceRegisterResult } from "../api/types";
import { useI18n } from "../i18n";
import { useSession } from "../state/sessionContext";
import type { ResourcesPanelProps } from "./ResourcesPanel";

const command = "CR-01.resource.register.v1";

export function SecondaryGroup({ tenantId, communityId, onResourcesChanged }: ResourcesPanelProps) {
  const ru = useI18n().locale === "ru";
  const { subjectId } = useSession();
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [pending, setPending] = useState<{
    request: { request_id: string; idempotency_key: string; scope: object; expected_version: number; input: object };
    challenge: Awaited<ReturnType<typeof confirmDevice>>;
  }>();
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);

  async function submit() {
    if (busy || !subjectId || !name.trim()) return;
    setBusy(true);
    setError("");
    let sent = false;
    try {
      if (!pending) {
        const workspace = await personalProjects({ op: "list" });
        const project = workspace.projects.find(p => p.project_id === tenantId);
        if (!mounted.current || workspace.selected_project_id !== tenantId ||
            !project || project.community_id !== communityId || project.links_stale ||
            project.state !== "ACTIVE" || !project.authority_version ||
            project.connection_assurance !== "DEVICE_ED25519_V1") throw Error();
        const request = {
          request_id: newRequestId("ft-group"),
          idempotency_key: newIdempotencyKey("ft-group"),
          scope: { kind: "TENANT", tenant_id: tenantId },
          expected_version: project.authority_version,
          input: { community_id: communityId, resource_type: "GROUP", name: name.trim() },
        };
        const device = await prepareDevice(subjectId, tenantId);
        if (!mounted.current || !device.saved) throw Error();
        const challenge = await confirmDevice(device, command, request);
        if (challenge.enrolling) throw Error();
        if (mounted.current) setPending({ request, challenge });
        return;
      }
      const { request, challenge } = pending;
      const proof = await proveDevice(challenge.device, command, request,
        challenge.challenge, challenge.expires, () => mounted.current);
      if (!mounted.current) return;
      sent = true;
      const response = await callContract<ResourceRegisterResult>(command, {
        ...request, security_references: { proof_id: proof },
      }, { mutation: true });
      const result = response.result;
      if (response.request_id !== request.request_id || !result.resource_id ||
          result.role !== "SECONDARY" || result.state !== "STAGED" ||
          result.community_id !== communityId || result.resource_type !== "GROUP") throw Error();
      if (mounted.current) await onResourcesChanged?.();
    } catch {
      if (mounted.current) {
        setPending(undefined);
        setError(sent
          ? (ru ? "Обновите список перед повторной попыткой." : "Refresh the list before retrying.")
          : (ru ? "Проверьте проект и используйте привязанное устройство." : "Check the project and use the linked device."));
      }
    } finally {
      if (mounted.current) setBusy(false);
    }
  }

  return (
    <form className="stack-sm" onSubmit={event => { event.preventDefault(); void submit(); }}>
      <strong>{ru ? "Дополнительная группа" : "Additional group"}</strong>
      <p>{ru ? "Будет сохранено только название. Проверка Telegram для дополнительных групп пока недоступна."
        : "Only the name will be saved. Telegram checks for additional groups are currently unavailable."}</p>
      <label>{ru ? "Название группы" : "Group name"}
        <input style={{ width: "100%", boxSizing: "border-box" }} required maxLength={80}
          value={name} disabled={busy || !!pending} onChange={event => setName(event.target.value)} />
      </label>
      <button className="setup-tab" disabled={busy || !name.trim()} type="submit">
        {pending ? (ru ? "Подписать и добавить" : "Sign and add") : (ru ? "Добавить группу" : "Add group")}
      </button>
      {pending && <button type="button" disabled={busy} onClick={() => setPending(undefined)}>
        {ru ? "Отмена" : "Cancel"}
      </button>}
      {error && <p role="alert">{error}</p>}
    </form>
  );
}
