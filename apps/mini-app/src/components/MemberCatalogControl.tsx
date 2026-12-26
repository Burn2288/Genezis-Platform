import { useEffect, useRef, useState } from "react";
import { confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { ftRequest } from "../api/ftRequest";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";

type Props = { projectId: string; joinId: string; locale: "ru" | "en" };
type Offer = { available: boolean; enabled: boolean; version: number };
type Challenge = Awaited<ReturnType<typeof confirmDevice>>;
const command = "FT.projects.access.v1";

export function MemberCatalogControl(props: Props) {
  const session = useSession();
  const home = useHome();
  const project = home.activeProject;
  if (!props.joinId || !session.subjectId || home.lastError ||
      home.homeContext?.subject_id !== session.subjectId ||
      project?.project_id !== props.projectId || project.state !== "ACTIVE" ||
      project.presentation_role !== "OWNER") return null;

  return <Control key={JSON.stringify([session.sessionKey, session.subjectId, props.projectId, props.joinId])}
    {...props} subjectId={session.subjectId} />;
}

function Control({ projectId, joinId, locale, subjectId }: Props & { subjectId: string }) {
  const ru = locale === "ru";
  const [offer, setOffer] = useState<Offer>();
  const [pending, setPending] = useState<Challenge>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [revision, reload] = useState(0);
  const current = useRef<AbortController | null>(null);
  const running = useRef(false);

  useEffect(() => {
    const controller = new AbortController();
    current.current = controller;
    void ftRequest<Offer>("projects", {
      op: "catalog_offer", project_id: projectId, join_id: joinId,
    }, controller.signal).then(result => {
      if (!controller.signal.aborted && result.available === true &&
          typeof result.enabled === "boolean" && Number.isSafeInteger(result.version) &&
          result.version > 0) setOffer(result);
    }).catch(() => { /* Hide controls when the offer cannot be verified. */ });
    return () => controller.abort();
  }, [projectId, joinId, revision]);

  useEffect(() => {
    if (!pending) return;
    const timer = window.setTimeout(() => {
      setPending(undefined);
      setError(ru ? "Время подтверждения истекло." : "Confirmation expired.");
    }, Math.max(0, pending.expires - Date.now()));
    return () => window.clearTimeout(timer);
  }, [pending, ru]);

  async function run() {
    const signal = current.current?.signal;
    if (!offer || !signal || signal.aborted || running.current) return;
    running.current = true;
    setBusy(true);
    setError("");
    const payload = {
      project_id: projectId, expected_version: offer.version,
      purpose: "MEMBER_CATALOG", join_id: joinId, enable: !offer.enabled,
    };
    try {
      if (!pending) {
        const device = await prepareDevice(subjectId, projectId);
        if (signal.aborted) return;
        const challenge = device.saved && await confirmDevice(device, command, payload);
        if (signal.aborted) return;
        if (!challenge || challenge.enrolling) {
          setError(ru ? "Откройте проект в привязанном браузере." : "Use the linked browser.");
          return;
        }
        setPending(challenge);
        return;
      }
      setPending(undefined);
      const proofId = await proveDevice(pending.device, command, payload,
        pending.challenge, pending.expires, () => !signal.aborted);
      if (signal.aborted) return;
      const result = await ftRequest<{ updated: boolean }>("projects", {
        op: "set_catalog", project_id: projectId, expected_version: payload.expected_version,
        join_id: joinId, enable: payload.enable, proof_id: proofId,
      }, signal);
      if (result.updated !== true) throw Error();
    } catch {
      if (!signal.aborted) setError(ru ? "Изменение не подтверждено. Проверьте текущее состояние."
        : "Change unconfirmed. Check the current setting.");
    } finally {
      running.current = false;
      if (!signal.aborted) {
        setBusy(false);
        if (pending) {
          setOffer(undefined);
          reload(n => n + 1);
        }
      }
    }
  }

  if (!offer) return null;
  const action = offer.enabled ? (ru ? "Отключить запросы" : "Disable requests")
    : (ru ? "Разрешить запросы пространств" : "Allow space requests");
  return <section className="at-box stack-sm">
    <h3>{ru ? "Запросы пространств" : "Space requests"} · {offer.enabled
      ? (ru ? "Разрешены" : "Enabled") : (ru ? "Отключены" : "Disabled")}</h3>
    <p>{ru
      ? "С разрешением участник может просматривать каталог пространств, отправлять и отслеживать свои запросы. Изменение настройки не выдаёт доступ к пространству и не отзывает действующий пропуск."
      : "When enabled, the member can view the space catalog and submit and track their own requests. Changing this setting neither grants space access nor revokes an existing pass."}</p>
    {error && <p role="alert">{error}</p>}
    <button type="button" disabled={busy} onClick={() => void run()}>
      {busy ? (ru ? "Проверяем…" : "Checking…") : pending
        ? (ru ? "Подтвердить на устройстве" : "Confirm on device") + " · " + action : action}
    </button>
    {pending && <button type="button" disabled={busy} onClick={() => setPending(undefined)}>
      {ru ? "Отмена" : "Cancel"}
    </button>}
  </section>;
}
