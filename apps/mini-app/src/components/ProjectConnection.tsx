import { useEffect, useRef, useState, type FormEvent } from "react";
import { callContract, newRequestId, newIdempotencyKey } from "../api/client";
import {
  readResources,
  readCustodyStatus,
  listBindings,
} from "../api/management";
import type { PersonalProject } from "../api/ftProjects";
import type {
  ManagedResourceItem,
  CustodyReceiptStatusItem,
  BotBindingItem,
} from "../api/types";
import { useDraft } from "./sessionDraft";

type Snapshot = {
  groups: ManagedResourceItem[];
  receipts: readonly CustodyReceiptStatusItem[];
  bindings: readonly BotBindingItem[];
};
type Props = { project: PersonalProject };
const valid = (x: unknown): x is string => typeof x === "string" && !!x.trim();
const version = (x: unknown): x is number =>
  Number.isSafeInteger(x) && Number(x) > 0;

export function ProjectConnection({ project }: Props) {
  const [snapshot, set] = useState<Snapshot>();
  const [failed, fail] = useState(false);
  const [revision, reload] = useState(0);
  const [choice, pick] = useState("");
  const { project_id, community_id } = project;
  useEffect(() => {
    let live = true;
    fail(false);
    set(undefined);
    Promise.all([
      readResources(project_id),
      readCustodyStatus(project_id),
      listBindings(project_id),
    ])
      .then(([resources, status, bindings]) => {
        if (!live) return;
        const groups = resources.result.items.filter(
          (g) => g.community_id === community_id && g.resource_type === "GROUP",
        );
        if (
          !groups.every(
            (g) => valid(g.resource_id) && valid(g.name) && version(g.version),
          ) ||
          !Array.isArray(status.result.receipts) ||
          !status.result.receipts.every((r) => r && valid(r.resource_id)) ||
          !Array.isArray(bindings.result.items) ||
          !bindings.result.items.every(
            (b) =>
              b.project_id === project_id &&
              valid(b.binding_id) &&
              valid(b.bot_id) &&
              valid(b.primary_resource_id) &&
              version(b.version),
          )
        )
          throw Error();
        set({
          groups,
          receipts: status.result.receipts,
          bindings: bindings.result.items,
        });
      })
      .catch(() => {
        if (live) fail(true);
      });
    return () => {
      live = false;
    };
  }, [project_id, community_id, revision]);
  const group =
    snapshot?.groups.find((g) => g.resource_id === choice) ??
    snapshot?.groups[0];
  const refresh = () => reload((n) => n + 1);
  return (
    <section className="at-box ft-command">
      <h2>Подключение группы и бота</h2>
      {failed ? (
        <p role="alert">
          Не удалось проверить подключения проекта. Обновите данные или откройте
          проект заново.
        </p>
      ) : !snapshot ? (
        <p role="status">Проверяем подключения…</p>
      ) : (
        <>
          {group && (
            <label>
              Группа проекта
              <select
                value={group.resource_id}
                onChange={(e) => pick(e.target.value)}
              >
                {snapshot.groups.map((g) => (
                  <option value={g.resource_id} key={g.resource_id}>
                    {g.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          <ConnectionStep
            project={project}
            group={group}
            snapshot={snapshot}
            key={JSON.stringify([group?.resource_id, project.connection_assurance_unavailable])}
            refresh={refresh}
          />
        </>
      )}
      {(failed || snapshot) && (
        <button onClick={refresh}>Обновить подключения</button>
      )}
    </section>
  );
}

const labels = {
  "resource.register": "Зарегистрировать группу",
  "custody.intake": "Передать токен бота",
  "binding.stage": "Подготовить привязку",
  "resource.control.verify": "Проверить права бота",
  "binding.activate": "Активировать привязку",
};
type Action = keyof typeof labels;
type Request = {
  scope: { kind: string; tenant_id: string };
  request_id: string;
  idempotency_key: string;
  expected_version: number;
  input: Record<string, string | number>;
};
type Pending = {
  request: Request;
  challenge: string;
  expires: number;
  proof?: string;
  approval?: string;
};
type Result = Record<string, unknown>;

function ConnectionStep({
  project,
  group,
  snapshot,
  refresh,
}: Props & {
  group?: ManagedResourceItem;
  snapshot: Snapshot;
  refresh: () => void;
}) {
  const [name, rename] = useDraft(`group:${project.project_id}`);
  const [chat, changeChat] = useDraft(
    `chat:${project.project_id}:${group?.resource_id ?? ""}`,
  );
  const [busy, wait] = useState(false);
  const [error, fail] = useState("");
  const [phase, setPhase] = useState<
    "input" | "prove" | "approval" | "unknown"
  >("input");
  // The exact confirmed request is needed for proof and consumption. Never put it in drafts or storage.
  const pending = useRef<Pending | null>(null);
  const mounted = useRef(true);
  const inFlight = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      pending.current = null;
    };
  }, []);
  useEffect(() => {
    const active = pending.current;
    if (!active || busy) return;
    const timer = window.setTimeout(
      () => {
        if (pending.current !== active || inFlight.current) return;
        pending.current = null;
        setPhase("unknown");
        fail("Время подтверждения истекло. Обновите подключения.");
      },
      Math.max(0, active.expires - Date.now()),
    );
    return () => window.clearTimeout(timer);
  }, [phase, busy]);
  const binding =
    group &&
    snapshot.bindings.find(
      (b) =>
        b.primary_resource_id === group.resource_id &&
        b.binding_state !== "DISABLED",
    );
  const receipt =
    group &&
    snapshot.receipts.find(
      (r) =>
        r.resource_id === group.resource_id &&
        r.receipt_usable === true &&
        r.receipt_state === "STORED" &&
        r.purpose === "STAGE" &&
        valid(r.custody_receipt_id) &&
        version(r.receipt_version),
    );
  const verified =
    group &&
    ["VERIFIED", "ACTIVE"].includes(group.state) &&
    valid(group.evidence_id);
  if (binding?.binding_state === "ACTIVE")
    return verified ? (
      <p role="status">
        Группа подключена. Привязка бота {binding.bot_id} активна. Перейдите к
        командам.
      </p>
    ) : (
      <p role="alert">Привязка активна, но права бота не подтверждены.</p>
    );
  if (project.connection_assurance_unavailable)
    return (
      <p role="status">
        Чтобы подключить группу и бота, попросите администратора платформы
        настроить подтверждение действий.
      </p>
    );
  if (binding && binding.binding_state !== "STAGED")
    return <p role="alert">Проверьте состояние привязки.</p>;
  const action: Action = !group
    ? "resource.register"
    : !binding
      ? receipt
        ? "binding.stage"
        : "custody.intake"
      : verified
        ? "binding.activate"
        : "resource.control.verify";
  const command_id = `CR-01.${action}.v1`;
  const scope = { kind: "TENANT", tenant_id: project.project_id };
  function createRequest(form: FormData): Request {
    let input: Request["input"];
    switch (action) {
      case "resource.register":
        input = {
          community_id: project.community_id,
          name: name.trim(),
          resource_type: "GROUP",
        };
        break;
      case "custody.intake":
        input = {
          resource_id: group!.resource_id,
          purpose: "STAGE",
          token: String(form.get("token") ?? "").trim(),
        };
        break;
      case "binding.stage":
        input = {
          resource_id: group!.resource_id,
          custody_receipt_id: receipt!.custody_receipt_id,
          expected_receipt_version: receipt!.receipt_version,
        };
        break;
      case "resource.control.verify":
        input = {
          resource_id: group!.resource_id,
          provider_chat_id: chat.trim(),
        };
        break;
      case "binding.activate":
        input = {
          intent: "BINDING",
          binding_id: binding!.binding_id,
          verification_id: group!.evidence_id!,
        };
        break;
    }
    return {
      request_id: newRequestId("ft-setup"),
      idempotency_key: newIdempotencyKey("ft-setup"),
      scope,
      expected_version:
        action === "binding.activate"
          ? binding!.version
          : (group?.version ?? 1),
      input,
    };
  }
  function confirmed(r: Result) {
    switch (action) {
      case "resource.register":
        return (
          valid(r.resource_id) &&
          r.community_id === project.community_id &&
          r.resource_type === "GROUP" &&
          r.state === "STAGED" &&
          version(r.version)
        );
      case "custody.intake":
        return (
          r.state === "STORED" &&
          r.receipt_usable === true &&
          valid(r.custody_receipt_id) &&
          valid(r.bot_id) &&
          version(r.receipt_version)
        );
      case "binding.stage":
        return (
          r.resource_id === group?.resource_id &&
          r.custody_receipt_id === receipt?.custody_receipt_id &&
          r.bot_id === receipt?.bot_id &&
          r.state === "STAGED" &&
          valid(r.binding_id) &&
          version(r.version)
        );
      case "resource.control.verify":
        return (
          r.resource_id === group?.resource_id &&
          r.state === "VERIFIED" &&
          valid(r.evidence_id) &&
          version(r.version)
        );
      case "binding.activate":
        return (
          r.binding_id === binding?.binding_id &&
          r.intent === "BINDING" &&
          r.state === "ACTIVE" &&
          version(r.version)
        );
    }
  }
  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (inFlight.current || phase === "unknown") return;
    const form = new FormData(e.currentTarget);
    for (const field of e.currentTarget.querySelectorAll<HTMLInputElement>(
      "input[type=password]",
    ))
      field.value = "";
    inFlight.current = true;
    wait(true);
    fail("");
    try {
      const current = pending.current;
      if (phase !== "input" && (!current || current.expires <= Date.now()))
        throw Error();
      if (phase === "approval" && current?.proof && current.approval) {
        const result = await callContract<Result>(
          command_id,
          {
            ...current.request,
            security_references: {
              proof_id: current.proof,
              approval_ids: [current.approval],
            },
          },
          { mutation: true },
        );
        if (!mounted.current) return;
        if (
          result.request_id !== current.request.request_id ||
          !confirmed(result.result)
        )
          throw Error();
        pending.current = null;
        if (action === "resource.register") rename("");
        if (action === "resource.control.verify") changeChat("");
        refresh();
        return;
      }
      const request = current?.request ?? createRequest(form);
      const input = current
        ? {
            op: "prove",
            command_id,
            request,
            challenge_id: current.challenge,
            factor_id: String(form.get("factor")).trim(),
            credential: form.get("credential"),
          }
        : { op: "confirm", command_id, request };
      const { result: r } = await callContract<Result>(
        "CR-14.assurance.establish.v1",
        { request_id: newRequestId("ft-confirm"), scope, input },
        { mutation: true },
      );
      if (!mounted.current) return;
      const deadline =
        typeof r.expires_at === "number"
          ? r.expires_at * 1000
          : typeof r.expires_at === "string"
            ? Date.parse(r.expires_at)
            : NaN;
      if (!Number.isFinite(deadline) || deadline <= Date.now()) throw Error();
      const expires = Math.min(deadline, Date.now() + 15 * 60 * 1000);
      if (
        !current &&
        r.next_action === "PROVE" &&
        valid(r.challenge_id) &&
        valid(r.intent_id)
      ) {
        pending.current = { request, challenge: r.challenge_id, expires };
        setPhase("prove");
      } else if (
        current &&
        r.next_action === "APPROVE" &&
        r.approval_status === "PENDING" &&
        valid(r.approval_id) &&
        valid(r.proof_id) &&
        r.reference_id === r.proof_id
      ) {
        pending.current = {
          ...current,
          expires,
          proof: r.proof_id,
          approval: r.approval_id,
        };
        setPhase("approval");
      } else throw Error();
    } catch {
      if (!mounted.current) return;
      pending.current = null;
      setPhase("unknown");
      fail(
        phase === "approval"
          ? "Результат операции не подтверждён. Обновите подключения перед новой попыткой."
          : "Подтверждение не получено. Проверьте доступ и данные, затем обновите подключения.",
      );
    } finally {
      inFlight.current = false;
      if (mounted.current) wait(false);
    }
  }
  return (
    <form className="stack-md" onSubmit={submit} autoComplete="off">
      <h3>{labels[action]}</h3>
      {phase === "input" && action === "resource.register" && (
        <label>
          Название группы
          <input
            disabled={busy}
            required
            maxLength={120}
            value={name}
            onChange={(e) => rename(e.target.value)}
          />
        </label>
      )}
      {phase === "input" && action === "custody.intake" && (
        <label>
          Токен бота Telegram
          <input
            disabled={busy}
            type="password"
            name="token"
            required
            autoComplete="new-password"
          />
        </label>
      )}
      {phase === "input" && action === "resource.control.verify" && (
        <label>
          Назначьте бота администратором группы и укажите ID чата Telegram
          <input
            disabled={busy}
            required
            pattern="-[1-9][0-9]*"
            value={chat}
            onChange={(e) => changeChat(e.target.value)}
          />
        </label>
      )}
      {phase === "prove" && (
        <>
          <label>
            Идентификатор фактора
            <input disabled={busy} required name="factor" maxLength={128} />
          </label>
          <label>
            Код подтверждения
            <input
              disabled={busy}
              required
              name="credential"
              type="password"
              autoComplete="one-time-code"
            />
          </label>
        </>
      )}
      {phase === "approval" && (
        <p>
          Дождитесь одобрения запроса {pending.current?.approval} уполномоченным
          проверяющим. Затем выполните действие.
        </p>
      )}
      {error && <p role="alert">{error}</p>}
      {(phase === "prove" || phase === "approval") && (
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            pending.current = null;
            setPhase("input");
          }}
        >
          Отменить действие
        </button>
      )}
      {phase !== "unknown" && (
        <button
          disabled={busy || (action === "resource.register" && !name.trim())}
        >
          {busy
            ? "Проверяем…"
            : phase === "input"
              ? "Запросить подтверждение"
              : phase === "prove"
                ? "Подтвердить действие"
                : labels[action]}
        </button>
      )}
    </form>
  );
}
