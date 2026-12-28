import { useEffect, useRef, useState } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { personalProjects } from "../api/ftProjects";
import type { ManagedResourceItem, ResourceRegisterResult } from "../api/types";
import { useI18n } from "../i18n";
import { useSession } from "../state/sessionContext";
import type { InitialSpacesReadResult } from "../api/spaces";
import type { ResourcesPanelProps } from "./ResourcesPanel";

type Verification = {
  resource_id: string;
  state: "VERIFIED";
  evidence_id: string;
  version: number;
  bot_rights: { is_administrator: boolean };
};

type Configured = { id: string; intent: "CONFIGURE"; version: number; entry_policy_revision: number;
  initial_space_policy_revision: number; state: string };

export function GroupSettings(props: ResourcesPanelProps & { resource: ManagedResourceItem }) {
  const ru = useI18n().locale === "ru";
  const [open, setOpen] = useState(false);
  const [policy, setPolicy] = useState<InitialSpacesReadResult | null>();
  const { resource, tenantId, communityId } = props;
  useEffect(() => {
    if (!open) return;
    const controller = new AbortController();
    const signal = controller.signal;
    setPolicy(undefined);
    callContract<InitialSpacesReadResult>("CR-01.initial_spaces.read.v1", {
      request_id: newRequestId("group-settings"),
      scope: { kind: "TENANT", tenant_id: tenantId, resource_id: resource.resource_id },
      input: { community_id: communityId },
    }, { mutation: false, signal }).then(({ result }) => {
      if (signal.aborted) return;
      if (result.community_id !== communityId || result.resource_id !== resource.resource_id ||
          result.state !== "PUBLISHED" || !result.entry_policy_id || result.entry_policy_id === result.policy_id ||
          !Number.isSafeInteger(result.community_version) || result.community_version < 1 ||
          !Array.isArray(result.initial_space_ids) || !["STRICT", "FLEXIBLE"].includes(result.entry_mode)) throw Error();
      setPolicy(result);
    }).catch(() => { if (!signal.aborted) setPolicy(null); });
    return () => controller.abort();
  }, [open, resource.resource_id, tenantId, communityId]);

  return <details onToggle={event => setOpen(event.currentTarget.open)}>
    <summary>{ru ? "Настройки группы" : "Group settings"}</summary>
    {open && (policy === undefined ? (ru ? "Загрузка…" : "Loading…")
      : !policy ? (ru ? "Нет доступных настроек входа для этой группы." : "Entry settings unavailable for this group.")
      : <>
        <p>{ru ? "Режим входа" : "Entry mode"} — {policy.entry_mode === "STRICT"
          ? (ru ? "Строгий" : "Strict") : (ru ? "Гибкий" : "Flexible")}</p>
        <p>{ru ? "Начальных пространств" : "Initial spaces"} — {policy.initial_space_ids.length}</p>
        <SecondaryGroup {...props} policy={policy} />
      </>)}
  </details>;
}

export function SecondaryGroup({ tenantId, communityId, onResourcesChanged, resource, policy }:
  ResourcesPanelProps & { resource?: ManagedResourceItem; policy?: InitialSpacesReadResult }) {
  const command = policy ? "CR-01.resource.update.v1" : resource ? "CR-01.resource.control.verify.v1" : "CR-01.resource.register.v1";
  const ru = useI18n().locale === "ru";
  const { subjectId } = useSession();
  const [value, setValue] = useState(policy ? resource!.name : resource?.provider_chat_id ?? "");
  const valid = policy ? !!value.trim() && value.trim() !== resource!.name : resource ? /^-[1-9]\d{0,15}$/.test(value.trim()) : !!value.trim();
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
    if (busy || !subjectId || !valid) return;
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
          expected_version: resource?.version ?? project.authority_version,
          input: policy ? {
            intent: "CONFIGURE", name: value.trim(), resource_id: resource!.resource_id,
            expected_policy_revision: policy.community_version, entry_mode: policy.entry_mode,
            initial_space_ids: policy.initial_space_ids,
          } : resource
            ? { resource_id: resource.resource_id, provider_chat_id: value.trim() }
            : { community_id: communityId, name: value.trim() },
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
      const response = await callContract<ResourceRegisterResult | Verification | Configured>(command, {
        ...request, security_references: { proof_id: proof },
      }, { mutation: true });
      const result = response.result;
      if (response.request_id !== request.request_id) throw Error();
      if (policy) {
        if (!("id" in result) || result.id !== resource!.resource_id || result.intent !== "CONFIGURE" ||
            result.version !== resource!.version + 1 || result.state !== "ACTIVE" ||
            result.entry_policy_revision !== policy.entry_policy_revision + 1 ||
            result.initial_space_policy_revision !== policy.policy_revision + 1) throw Error();
      } else if (!("resource_id" in result) || !result.resource_id) throw Error();
      else if (resource) {
        if (!("evidence_id" in result) || result.resource_id !== resource.resource_id ||
            result.state !== "VERIFIED" || result.version !== resource.version + 1 ||
            !result.evidence_id || result.evidence_id === resource.evidence_id ||
            result.bot_rights?.is_administrator !== true) throw Error();
      } else if (!("role" in result) || result.role !== "SECONDARY" || result.state !== "STAGED" ||
          result.community_id !== communityId || result.kind !== "UNVERIFIED_TELEGRAM") throw Error();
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
    <form className="r4-form s3-scope" onSubmit={event => { event.preventDefault(); void submit(); }}>
      {policy ? <p>{ru ? "Название изменится только в проекте. Настройки входа сохранятся."
        : "Only the project label changes. Entry settings stay the same."}</p> : resource ? <p>{ru
        ? "Вы и бот должны быть администраторами. Тип ресурса определится при проверке."
        : "You and the bot must both be administrators. Verification identifies the resource type."}</p>
        : <strong>{ru ? "Добавить группу, супергруппу или канал" : "Add a group, supergroup or channel"}</strong>}
      <label>{resource && !policy ? (ru ? "ID группы или канала в Telegram" : "Telegram group or channel ID")
        : (ru ? "Название ресурса" : "Resource name")}
        <input style={{ width: "100%", boxSizing: "border-box" }} required maxLength={policy ? 120 : resource ? 17 : 80}
          placeholder={resource && !policy ? "-100…" : undefined} readOnly={!policy && !!resource?.provider_chat_id}
          value={value} disabled={busy || !!pending} onChange={event => setValue(event.target.value)} />
      </label>
      {!policy && resource && !!value.trim() && !valid && !resource.provider_chat_id &&
        <p role="alert">{ru ? "Введите отрицательный номер чата без пробелов." : "Enter a negative chat ID without spaces."}</p>}
      {pending && <p role="status">{ru ? "Проверьте данные перед подписью." : "Review the details before signing."}</p>}
      <button className="r4-primary" disabled={busy || !valid} type="submit">
        {policy ? pending ? (ru ? "Подписать и сохранить" : "Sign and save") : (ru ? "Изменить название" : "Rename")
          : resource
          ? pending ? (ru ? "Подписать и проверить" : "Sign and check") : (ru ? "Проверить права бота" : "Check bot permissions")
          : pending ? (ru ? "Подписать и добавить" : "Sign and add") : (ru ? "Добавить ресурс" : "Add resource")}
      </button>
      {pending && <button type="button" disabled={busy} onClick={() => setPending(undefined)}>
        {ru ? "Отмена" : "Cancel"}
      </button>}
      {error && <p role="alert">{error}</p>}
    </form>
  );
}
