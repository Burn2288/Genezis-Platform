import { useState } from "react";
import { R3Icon } from "./R3";
import "./R7ProfileIdentity.css";

export type R7Identity = {
  subjectId: string;
  sessionKey: string;
  telegramId?: string | number;
  name?: string;
  username?: string;
};

export type R7OwnProfile = {
  name: string;
  handles: string[];
};

type Props = {
  ru: boolean;
  own: R7OwnProfile | null;
  identity?: R7Identity;
  privacyPolicyUrl?: string;
  onOpen?: () => void;
};

function cleanName(value: unknown): string {
  return typeof value === "string" ? value.trim() : "";
}

function telegramNumber(value: unknown): string | null {
  if (typeof value === "number") {
    return Number.isSafeInteger(value) && value > 0 ? String(value) : null;
  }
  return typeof value === "string" && /^[1-9][0-9]{0,18}$/.test(value)
    ? value : null;
}

function policyLink(value?: string) {
  if (!value) return null;
  try {
    const url = new URL(value);
    return url.protocol === "https:" && !url.username && !url.password
      ? url.href : null;
  } catch {
    return null;
  }
}

function TelegramNumber({ id, ru }: { id: string; ru: boolean }) {
  const [state, set] = useState<"ready" | "copying" | "copied" | "manual">("ready");

  async function copy() {
    if (state === "copying") return;
    set("copying");
    try {
      if (!navigator.clipboard?.writeText) throw new Error();
      await navigator.clipboard.writeText(id);
      set("copied");
    } catch {
      set("manual");
    }
  }

  return <div className="r7-person-id">
    <div className="r7-person-id-line">
      <label>
        <span className="r6-meta">Telegram ID</span>
        <input readOnly value={id} dir="ltr" aria-label="Telegram ID"
          onFocus={event => event.currentTarget.select()} />
      </label>
      <button type="button" disabled={state === "copying"}
        onClick={() => void copy()}>
        {state === "copied" ? (ru ? "Скопировано" : "Copied")
          : state === "copying" ? (ru ? "Копируем…" : "Copying…")
          : (ru ? "Копировать" : "Copy")}
      </button>
    </div>
    <small role="status">
      {state === "manual" ? (ru
        ? "Выделите номер и скопируйте его вручную."
        : "Select the number and copy it manually.")
        : state === "copied" ? (ru ? "Telegram ID скопирован." : "Telegram ID copied.") : ""}
    </small>
  </div>;
}

export function R7ProfileIdentity({ ru, own, identity, privacyPolicyUrl, onOpen }: Props) {
  const name = cleanName(identity?.name) || cleanName(own?.name);
  const telegramName = cleanName(identity?.username).replace(/^@/, "");
  const username = /^[a-zA-Z0-9_]{1,32}$/.test(telegramName) ? telegramName : "";
  const id = telegramNumber(identity?.telegramId);
  const policy = policyLink(privacyPolicyUrl);
  const initials = name.split(/\s+/u).filter(Boolean).slice(0, 2)
    .map(word => Array.from(word)[0] ?? "").join("").toLocaleUpperCase(ru ? "ru" : "en");
  const handles = own?.handles ?? [];
  const label = name || (ru ? "Мой аккаунт" : "My account");
  const summary = <>
    <span className="r7-person-avatar" aria-hidden="true">
      {initials || <R3Icon name="user" size={20} />}
    </span>
    <span className="r7-person-name">
      <strong><bdi>{label}</bdi></strong>
      {username ? <small><bdi dir="ltr">@{username}</bdi> · Telegram</small>
        : handles.length ? <small><bdi dir="ltr">@{handles[0]}</bdi> · GENEZIS</small>
        : onOpen && name ? <small>{ru ? "Мой аккаунт" : "My account"}</small> : null}
    </span>
  </>;
  if (onOpen) return <button type="button" className="r7-person-card"
    data-testid="r7-profile-card" aria-haspopup="dialog"
    aria-label={(ru ? "Мой аккаунт" : "My account") + (name ? " · " + name : "")}
    onClick={onOpen}>
    {summary}<R3Icon name="go" size={16} />
  </button>;

  return <section className="r7-person-details" data-testid="r7-profile-details"
    aria-label={ru ? "Сведения об аккаунте" : "Account information"}>
    {(name || username || handles.length > 0) &&
      <div className="r7-person-card">{summary}</div>}
    {handles.length > 0 && (username || handles.length > 1) &&
      <div className="r7-person-field">
        <small className="r6-meta">{ru ? "Имена в GENEZIS" : "GENEZIS usernames"}</small>
        {handles.map(handle => <bdi dir="ltr" key={handle}>@{handle}</bdi>)}
      </div>}
    {id && <TelegramNumber key={id} id={id} ru={ru} />}
    {policy && <a className="r7-person-policy" href={policy}
      target="_blank" rel="noopener noreferrer">
      {ru ? "Политика конфиденциальности" : "Privacy policy"}
      <R3Icon name="go" size={16} />
    </a>}
    {!name && !username && !handles.length && !id &&
      <small className="r6-meta">{ru
        ? "Данные аккаунта пока недоступны."
        : "Account details are currently unavailable."}</small>}
  </section>;
}
