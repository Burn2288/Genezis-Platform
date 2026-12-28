import { R7Hint } from "./R7Support";
import "./S4R6.css";
import { useEffect, useRef, useState } from "react";
import { ftRequest } from "../api/ftRequest";
import { ApplicantForm } from "./ApplicantForm";

type Props = { locale: "ru" | "en" };
type OwnerProps = Props & { projectId: string };
type Community = { project_id: string; community_id: string; name: string };
type Invitation = { code: string; expires_at: number };

export function ApplicantEntry({ locale }: Props) {
  const ru = locale === "ru";
  const [opened, setOpened] = useState(false);
  const [items, setItems] = useState<Community[]>([]);
  const [selected, select] = useState<Community>();
  const [busy, wait] = useState(true);
  const [status, report] = useState<"failed" | "unconfirmed" | "accepted">();
  const pending = useRef<AbortController | null>(null);

  async function load(code?: string) {
    if (pending.current) return;
    const controller = new AbortController();
    pending.current = controller;
    wait(true);
    report(undefined);
    try {
      const { communities } = await ftRequest<{ communities: Community[] }>("projects",
        code ? { op: "accept_applicant", code } : { op: "my_applications" }, controller.signal);
      if (controller.signal.aborted) return;
      if (!Array.isArray(communities) || communities.some(c =>
        !c || ![c.project_id, c.community_id, c.name].every(v => typeof v === "string" && v.trim()))) {
        throw Error();
      }
      setItems(communities);
      if (code) {
        report("accepted");
        if (communities.length === 1) select(communities[0]);
      }
    } catch {
      if (!controller.signal.aborted) {
        setItems([]);
        report(code ? "unconfirmed" : "failed");
      }
    } finally {
      if (pending.current === controller) {
        pending.current = null;
        wait(false);
      }
    }
  }

  useEffect(() => {
    void load();
    return () => {
      pending.current?.abort();
      pending.current = null;
    };
  }, []);

  if (selected) return (
    <div data-s4r6="" data-r4-level="community-application" className="at-box stack-sm">
      <button type="button" data-r4-back className="r4-back" onClick={() => select(undefined)}>
        {ru ? "К списку анкет" : "Back to applications"}
      </button>
      <h3>{selected.name}</h3>
      <ApplicantForm projectId={selected.project_id} communityId={selected.community_id} locale={locale} />
    </div>
  );

  return (
    <details data-s4r6="" className="at-profile-details r82-invitation r82-community-invitation"
      open={opened} onToggle={e => setOpened(e.currentTarget.open)}>
      <summary>{ru ? "Вступить в сообщество" : "Join a community"}</summary>
      <div className="r82-invitation-help">
        <R7Hint ru={ru} title={ru ? "Вступление в сообщество" : "Join a community"}
          detail={ru ? "Код открывает анкету. Если доступно несколько анкет, выберите сообщество. Заполните анкету и дождитесь решения."
            : "The code opens an application. If several are available, choose the community. Complete the form and wait for a decision."}/>
      </div>
      <div className="r7-s4-bar r82-invitation-note">
        <small>{ru ? "Вступление после одобрения" : "Membership requires approval"}</small>
      </div>
      <form className="r7-invite" autoComplete="off" onSubmit={e => {
        e.preventDefault();
        if (busy) return;
        const field = e.currentTarget.elements.namedItem("code") as HTMLInputElement;
        const code = field.value.trim();
        field.value = "";
        if (code) void load(code);
      }}>
        <label>{ru ? "Код приглашения в сообщество" : "Community invitation code"}
          <input name="code" type="password" required pattern=".*\S.*" disabled={busy}
            autoComplete="off" autoCapitalize="none" autoCorrect="off" spellCheck={false}
            style={{ width: "100%", minWidth: 0, boxSizing: "border-box" }} />
        </label>
        <button className="r6-primary" disabled={busy}>{ru ? "Открыть анкету" : "Open application"}</button>
      </form>
      <section className="r7-applications">
        <div className="r7-s4-bar">
          <h3>{ru ? "Анкеты сообществ" : "Community applications"}</h3>
          <button type="button" className="r7-icon-action"
            aria-label={ru ? "Обновить" : "Refresh"}
            title={ru ? "Обновить" : "Refresh"}
            disabled={busy} onClick={() => void load()}>↻</button>
        </div>
        {status === "failed" && <p role="alert">{ru ? "Не удалось загрузить анкеты." : "Could not load applications."}</p>}
        {status === "unconfirmed" && <p role="alert">{ru
          ? "Принятие не подтверждено. Обновите список анкет и проверьте код."
          : "Acceptance could not be confirmed. Refresh the list and check your code."}</p>}
        {status === "accepted" && <p role="status">{ru
          ? "Код принят. Выберите доступную анкету."
          : "Code accepted. Choose an available application."}</p>}
        {busy && <p role="status">{ru ? "Загружаем анкеты…" : "Loading applications…"}</p>}
        {!busy && status !== "failed" && status !== "unconfirmed" &&
          (items.length ? <details key={status ?? "list"} open={status === "accepted" ? true : undefined}>
            <summary>{ru ? "Доступные анкеты" : "Available applications"} · {items.length}</summary>
            <div className="s4r6-list r6-list">{items.map(item => (
              <button className="s4r6-link r6-row" type="button" key={JSON.stringify([item.project_id, item.community_id])}
                onClick={() => select(item)}>{item.name}</button>
            ))}</div>
          </details> : <small>{ru ? "Доступных анкет пока нет" : "No applications available yet"}</small>)}
      </section>
    </details>
  );
}

export function InviteApplicant(props: OwnerProps) {
  return <InvitationPanel key={props.projectId} {...props} />;
}

function InvitationPanel({ projectId, locale }: OwnerProps) {
  const ru = locale === "ru";
  const [invitation, setInvitation] = useState<Invitation>();
  const [busy, wait] = useState(false);
  const [status, report] = useState<"failed" | "expired" | "copied" | "copyFailed">();
  const pending = useRef<AbortController | null>(null);
  useEffect(() => () => pending.current?.abort(), []);
  useEffect(() => {
    if (!invitation) return;
    const expires = invitation.expires_at * 1000;
    let timer: number;
    function expire() {
      const left = expires - Date.now();
      if (left > 0) {
        timer = window.setTimeout(expire, Math.min(left, 2147483647));
        return;
      }
      setInvitation(undefined);
      report("expired");
    }
    expire();
    return () => window.clearTimeout(timer);
  }, [invitation]);

  async function invite(id: string) {
    if (pending.current || !projectId || invitation) return;
    const controller = new AbortController();
    pending.current = controller;
    wait(true);
    report(undefined);
    try {
      const result = await ftRequest<Invitation>("projects", {
        op: "invite_applicant", project_id: projectId, target_telegram_id: id,
      }, controller.signal);
      if (typeof result.code !== "string" || !result.code.trim() || !Number.isSafeInteger(result.expires_at)
          || result.expires_at * 1000 <= Date.now() || result.expires_at > 8640000000000) throw Error();
      if (!controller.signal.aborted) setInvitation(result);
    } catch {
      if (!controller.signal.aborted) report("failed");
    } finally {
      pending.current = null;
      if (!controller.signal.aborted) wait(false);
    }
  }

  async function copy() {
    if (!invitation || busy || invitation.expires_at * 1000 <= Date.now()) return;
    wait(true);
    try {
      await navigator.clipboard.writeText(invitation.code);
      if (invitation.expires_at * 1000 > Date.now()) report("copied");
    } catch {
      if (invitation.expires_at * 1000 > Date.now()) report("copyFailed");
    } finally {
      wait(false);
    }
  }

  return (
    <details data-s4r6="" className="at-profile-details at-box">
      <summary>{ru ? "Пригласить в сообщество" : "Invite to community"}</summary>
      <p>{ru ? "Код открывает анкету. Передайте его лично заявителю."
        : "The code opens the application form. Share it privately with the applicant."}</p>
      {invitation ? <div className="stack-sm">
        <p>{ru ? "Код действует до " : "Code valid until "}
          {new Date(invitation.expires_at * 1000).toLocaleString(ru ? "ru-RU" : "en-US")}</p>
        <button type="button" disabled={busy} onClick={() => void copy()}>
          {ru ? "Скопировать код" : "Copy code"}
        </button>
        <button type="button" disabled={busy} onClick={() => { setInvitation(undefined); report(undefined); }}>
          {ru ? "Закрыть и убрать код" : "Dismiss code"}
        </button>
      </div> : <form className="stack-sm" onSubmit={e => {
        e.preventDefault();
        const field = e.currentTarget.elements.namedItem("recipient") as HTMLInputElement;
        void invite(field.value);
      }}>
        <label>{ru ? "Telegram ID заявителя" : "Applicant Telegram ID"}
          <input name="recipient" required inputMode="numeric" pattern="[1-9][0-9]{0,15}"
            maxLength={16} autoComplete="off" disabled={busy} />
        </label>
        <button className="r6-primary" disabled={busy || !projectId}>{ru ? "Создать приглашение" : "Create invitation"}</button>
      </form>}
      {status === "failed" && <p role="alert">{ru ? "Создание приглашения не подтверждено." : "Invitation creation could not be confirmed."}</p>}
      {status === "expired" && <p role="status">{ru ? "Срок действия кода истёк." : "The code has expired."}</p>}
      {status === "copied" && <p role="status">{ru ? "Код скопирован." : "Code copied."}</p>}
      {status === "copyFailed" && <p role="alert">{ru ? "Не удалось скопировать код. Проверьте разрешения буфера обмена." : "Could not copy the code. Check clipboard permissions."}</p>}
    </details>
  );
}
