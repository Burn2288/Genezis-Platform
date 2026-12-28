import { ProjectFactor } from "./ProjectFactor";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { personalProjects, type PersonalProject } from "../api/ftProjects";
import type { BotBindingItem } from "../api/types";

type Props = {
  binding: BotBindingItem;
  evidence?: string;
  en: boolean;
  finish: (result: "released" | "accepted" | "unknown") => void;
};
type Step = { request: ReturnType<typeof build>; expires: number; challenge: string; intent: string;
  proof?: string; approval?: string };
function build(b: BotBindingItem, target: string, evidence?: string) {
  return {
    request_id: newRequestId("byob-transfer"), idempotency_key: newIdempotencyKey("byob-transfer"),
    expected_version: b.version, scope: { kind: "TENANT", tenant_id: b.project_id },
    input: evidence ? { intent: "BINDING", binding_id: b.binding_id, verification_id: evidence }
      : { binding_id: b.binding_id, target_tenant_id: target },
  };
}
const valid = (v: unknown): v is string => typeof v === "string" && !!v.trim();

export function BotTransfer({ binding: b, evidence, en, finish }: Props) {
  const t = (ru: string, english: string) => en ? english : ru;
  const [choices, list] = useState<PersonalProject[]>();
  const [target, choose] = useState("");
  const [step, advance] = useState<Step>();
  const [error, report] = useState("");
  const [busy, wait] = useState(false);
  const live = useRef(false);
  const running = useRef(false);
  const command_id = evidence ? "CR-01.binding.activate.v1" : "CR-01.binding.transfer.v1";
  useEffect(() => {
    live.current = true;
    return () => { live.current = false; };
  }, []);
  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (running.current) return;
    running.current = true;
    wait(true);
    report("");
    let sent = false;
    try {
      if (!evidence && !choices) {
        const w = await personalProjects({ op: "list" });
        if (!live.current) return;
        if (w.selected_project_id !== b.project_id) throw Error();
        list(w.projects.filter(p => p.project_id !== b.project_id &&
          p.state === "ACTIVE" && !p.links_stale && !p.connection_assurance_unavailable));
        return;
      }
      if (!evidence && !choices?.some(p => p.project_id === target)) throw Error();
      const request = step?.request ?? build(b, target, evidence);
      if (step && Date.now() >= step.expires) throw Error();
      if (step?.proof && step.approval) {
        sent = true;
        const res = await callContract<Record<string, unknown>>(command_id, {
          ...request, security_references: { proof_id: step.proof, approval_ids: [step.approval] },
        }, { mutation: true });
        const r = res.result;
        if (res.request_id !== request.request_id || !valid(r.operation_id) || !valid(r.binding_id) ||
            (evidence ? r.intent !== "BINDING" || r.binding_id !== b.binding_id || r.state !== "ACTIVE" || r.version !== b.version + 1
              : r.binding_id === b.binding_id || r.state !== "STAGED" || r.version !== 1 || r.source_version !== b.version + 1))
          throw Error();
        if (live.current) finish(evidence ? "accepted" : "released");
        return;
      }
      const form = new FormData(e.currentTarget);
      e.currentTarget.querySelectorAll<HTMLInputElement>("input[type=password]").forEach(i => { i.value = ""; });
      const request_id = newRequestId("byob-review");
      const input = step ? { op: "prove", command_id, request, challenge_id: step.challenge,
        factor_id: String(form.get("factor")).trim(), credential: form.get("credential") }
        : { op: "confirm", command_id, request };
      const response = await callContract<Record<string, unknown>>("CR-14.assurance.establish.v1",
        { request_id, scope: request.scope, input }, { mutation: true });
      if (!live.current) return;
      const r = response.result;
      const expires = typeof r.expires_at === "number" ? r.expires_at * 1000 : Date.parse(String(r.expires_at));
      if (response.request_id !== request_id || !(expires > Date.now())) throw Error();
      if (!step && r.next_action === "PROVE" && valid(r.challenge_id) && valid(r.intent_id)) {
        advance({ request, expires, challenge: r.challenge_id, intent: r.intent_id });
      } else if (step && r.intent_id === step.intent && r.state === "ACTIVE" && r.next_action === "APPROVE" && r.approval_status === "PENDING" &&
          valid(r.approval_id) && valid(r.proof_id) && r.reference_id === r.proof_id) {
        advance({ ...step, expires, approval: r.approval_id, proof: r.proof_id });
      } else throw Error();
    } catch {
      if (!live.current) return;
      if (sent) finish("unknown");
      else {
        advance(undefined);
        report(t("Подтверждение недоступно. Проверьте подготовку привязки и доступ к согласованию.",
          "Confirmation unavailable. Check the staged binding and reviewer access."));
      }
    } finally {
      running.current = false;
      if (live.current) wait(false);
    }
  }
  return <form className="r4-form s3-scope" onSubmit={submit}>
    <strong>{evidence ? t("Принятие переноса", "Accept transfer") : t("Выбор проекта", "Choose a project")}</strong>
    {evidence ? <p>{t("Ожидается принятие переноса. Для активации требуется отдельное согласование.",
      "Transfer pending. Activation requires separate approval.")}</p> : choices && <>
      <p>{t("Сначала подготовьте этого же бота в целевом проекте. Перенос отключит исходную привязку. В целевом проекте понадобится отдельная активация.",
        "Stage the same bot in the destination first. Transfer disables the source binding. Activate separately at the destination.")}</p>
      {!choices.length ? <p>{t("Нет других доступных проектов.", "No other projects available.")}</p> :
        <label>{t("Целевой проект", "Destination project")}
          <select required disabled={!!step || busy} value={target} onChange={e => choose(e.target.value)}>
            <option value="">{t("Выберите проект", "Select a project")}</option>
            {choices.map(p => <option key={p.project_id} value={p.project_id}>{p.name}{choices.filter(other => other.name === p.name).length > 1 ? " · " + p.project_id : ""}</option>)}
          </select>
        </label>}
    </>}
    {step && !step.approval && <>
      <ProjectFactor key={b.project_id} project={b.project_id} en={!!en} busy={busy} />
      <label>{t("Подтверждение фактора", "Factor credential")}<input name="credential" type="password" autoComplete="off" required /></label>
    </>}
    {step && <p>{t("Бот", "Bot")} <bdi>{b.bot_id}</bdi> · {t("Проект назначения", "Destination")} <bdi>{choices?.find(p => p.project_id === target)?.name || target || b.project_id}</bdi>
      {" · "}{t("Подтверждение до", "Confirm by")} {new Date(step.expires).toLocaleString(en ? "en-GB" : "ru-RU")}</p>}
    {step?.approval && <p>{t("Дождитесь независимого одобрения запроса", "Wait for independent approval of request")} <bdi>{step.approval}</bdi></p>}
    <button className={step?.approval ? "r4-danger" : "r4-primary"} disabled={busy || (!!choices && !target)}>
      {step?.approval ? (evidence ? t("Активировать", "Activate") : t("Выполнить перенос", "Complete transfer"))
        : step ? t("Запросить согласование", "Request approval")
          : evidence ? t("Принять перенос", "Accept transfer")
            : choices ? t("Подтвердить выбор", "Confirm destination") : t("Перенести привязку", "Transfer binding")}
    </button>
    {(choices || step) && <button type="button" className="r4-secondary" disabled={busy} onClick={() => {
      advance(undefined); list(undefined); choose(""); report("");
    }}>{t("Отменить", "Cancel")}</button>}
    {error && <p role="alert">{error}</p>}
  </form>;
}
