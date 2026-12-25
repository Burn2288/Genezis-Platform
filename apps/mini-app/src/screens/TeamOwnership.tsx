import { useEffect, useRef, useState } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import type { TeamListResult } from "../api/types";
import { useI18n } from "../i18n";

type Choice = { target_subject_id: string; approval_id: string; expires_at: string };
type Transfer = { coordinator_available?: boolean; source_owner_id: string; version: number } & (
  | { state: "OWNER"; choices: Choice[] }
  | { state: "PENDING_ACCEPTANCE"; target_subject_id: string; transfer_id: string; expires_at: string }
);
type Props = {
  team: TeamListResult & { owner_transfer?: Transfer };
  subject: string;
  done: (accepted: boolean) => Promise<void>;
};
const start = "CR-12.owner.transfer.v1";
const accept = "CR-12.owner.transfer.accept.v1";

export function TeamOwnership({ team, subject, done }: Props) {
  const { locale } = useI18n();
  const t = (ru: string, en: string) => locale === "ru" ? ru : en;
  const view = team.owner_transfer;
  if (!view || !Number.isSafeInteger(view.version) || view.version < 1) return null;
  const owner = view.source_owner_id;
  const active = (id: string) => !!id && team.members.some(m => m.subject_id === id && m.state === "ACTIVE");
  if (!active(owner) || !active(subject)) return null;
  const pending = view.state === "PENDING_ACCEPTANCE";
  if (subject !== owner && (!pending || view.target_subject_id !== subject)) return null;
  if (view.coordinator_available !== true) return <section className="at-box">
    <h2>{t("Передача владения проектом", "Project ownership transfer")}</h2>
    <p role="status">{t(
      "Передача недоступна. Сервер пока не может одновременно сменить владельца и отозвать прежние права доступа.",
      "Transfer unavailable. The server cannot yet change ownership and revoke previous access in one transaction.",
    )}</p>
    {pending && <p>{t("Заявка сохранена. Передача не завершена.", "The request is saved. Ownership has not changed.")}</p>}
  </section>;
  const choices = view.state === "OWNER" && Array.isArray(view.choices)
    ? view.choices.filter(c => c.approval_id && active(c.target_subject_id) &&
        owner !== c.target_subject_id && Date.parse(c.expires_at) > Date.now()) : [];
  return <section className="at-box">
    <h2>{t("Передача владения проектом", "Project ownership transfer")}</h2>
    <p>{t("Для передачи нужны независимое согласование, подтверждение получателя и завершение операции на сервере.",
      "Transfer requires independent approval, recipient confirmation and a successful server commit.")}</p>
    {pending ? (
      active(view.target_subject_id) && view.target_subject_id !== owner && view.transfer_id &&
      <Confirmation key={view.transfer_id} tenant={team.project_id} subject={subject}
        owner={owner} target={view.target_subject_id} expires={view.expires_at}
        version={view.version} transfer={view.transfer_id} done={done} />
    ) : choices.length ? choices.map(c =>
      <Confirmation key={c.approval_id} tenant={team.project_id} subject={subject}
        owner={owner} target={c.target_subject_id} expires={c.expires_at}
        version={view.version} approval={c.approval_id} done={done} />
    ) : <p>{t("Сначала требуется независимое согласование для выбранного получателя. После согласования обновите команду.",
      "Independent approval for the selected recipient is required. Refresh the team after approval.")}</p>}
  </section>;
}

function Confirmation({ tenant, subject, owner, target, expires, version, transfer, approval, done }: {
  tenant: string; subject: string; owner: string; target: string; expires: string;
  version: number; transfer?: string; approval?: string; done: Props["done"];
}) {
  const { locale } = useI18n();
  const t = (ru: string, en: string) => locale === "ru" ? ru : en;
  const live = useRef(false);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  const [busy, wait] = useState(false);
  const [blocked, block] = useState(false);
  const [error, report] = useState("");
  const [review, setReview] = useState<{
    request: ReturnType<typeof build>; challenge: Awaited<ReturnType<typeof confirmDevice>>;
  }>();
  const command = transfer ? accept : start;
  const deadline = Date.parse(expires);
  function build() {
    return {
      request_id: newRequestId("ownership"), idempotency_key: newIdempotencyKey("ownership"),
      expected_version: version, scope: { kind: "TENANT", tenant_id: tenant },
      input: transfer ? { transfer_id: transfer } : { recipient_selector: target, approval_id: approval },
    };
  }
  async function submit() {
    if (busy || blocked || !(deadline > Date.now()) ||
        (transfer ? subject !== target : subject !== owner || !approval)) return;
    wait(true);
    report("");
    let submitted = false;
    try {
      if (!review) {
        const request = build();
        const device = await prepareDevice(subject, tenant);
        if (!live.current) return;
        const challenge = await confirmDevice(device, command, request);
        if (challenge.enrolling) throw Error();
        if (live.current) setReview({ request, challenge });
        return;
      }
      const { request, challenge } = review;
      setReview(undefined);
      if (challenge.expires <= Date.now()) throw Error();
      const proof = await proveDevice(challenge.device, command, request,
        challenge.challenge, challenge.expires, () => live.current);
      if (!live.current || Date.now() >= Math.min(deadline, challenge.expires)) throw Error();
      submitted = true;
      const { result } = await callContract<{
        state: string; version: number; transfer_id: string; ownership_epoch: number;
      }>(command, { ...request, input: { ...request.input, proof_id: proof } }, { mutation: true });
      if (!result.transfer_id || (transfer
        ? result.state !== "COMPLETED" || result.transfer_id !== transfer ||
          result.version !== version + 1 || !Number.isSafeInteger(result.ownership_epoch) || result.ownership_epoch < 1
        : result.state !== "PENDING_ACCEPTANCE" || result.version !== 1)) throw Error();
      if (live.current) { block(true); await done(!!transfer); }
    } catch {
      if (!live.current) return;
      block(submitted);
      report(submitted ? t("Результат не подтверждён. Обновите команду перед повтором.",
        "Outcome unconfirmed. Refresh the team before retrying.") :
        t("Подтверждение недоступно. Проверьте зарегистрированное устройство и срок согласования.",
          "Confirmation unavailable. Check the registered device and approval expiry."));
    } finally { if (live.current) wait(false); }
  }
  if (!(deadline > Date.now())) return <p>{t("Срок истёк. Обновите команду.", "Expired. Refresh the team.")}</p>;
  return <article>
    <p>{owner.replace(/^subj-tg-/, "Telegram ")} → {target.replace(/^subj-tg-/, "Telegram ")}</p>
    <p>{t("Действует до", "Valid until")} {new Date(deadline).toLocaleString(locale)}</p>
    {transfer && subject === owner ? <p>{t("Ожидается принятие получателем.", "Awaiting recipient acceptance.")}</p> : <>
      {review && <p>{transfer ? t("Вы принимаете владение этим проектом.", "You are accepting ownership of this project.")
        : t("После принятия вы перестанете быть владельцем проекта.", "Once accepted, you will no longer own this project.")}</p>}
      <button disabled={busy || blocked} onClick={submit}>{review ? t("Подтвердить на устройстве", "Confirm on device")
        : transfer ? t("Принять владение", "Accept ownership") : t("Передать владение", "Transfer ownership")}</button>
      {review && <button disabled={busy} onClick={() => setReview(undefined)}>{t("Назад", "Back")}</button>}
    </>}
    {error && <p role="alert">{error}</p>}
  </article>;
}
