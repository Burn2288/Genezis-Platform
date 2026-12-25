import { useEffect, useRef, useState } from "react";
import { lookupProfile, type ProfileWire } from "../api/portal";

type Target = {
  id: string;
  audience: "COMMUNITY" | "PUBLIC";
  generation: number;
  version: number;
};

// This reference identifies a publication, never a session or a permission.
// The tenant always comes from the current workspace.
function parseReference(value: string): Target | null {
  const match = /^GENEZIS:(COMMUNITY|PUBLIC):([a-zA-Z0-9_-]{1,128}):(\d+):(\d+)$/.exec(value.trim());
  if (!match) return null;
  const generation = Number(match[3]);
  const version = Number(match[4]);
  if (![generation, version].every(n => Number.isSafeInteger(n) && n > 0)) return null;
  return { id: match[2], audience: match[1] === "PUBLIC" ? "PUBLIC" : "COMMUNITY", generation, version };
}

export function PublishedProfile({ tenant, own, ru }: {
  tenant: string;
  own?: ProfileWire | null;
  ru: boolean;
}) {
  const [reference, setReference] = useState("");
  const [message, setMessage] = useState("");
  const [view, setView] = useState<{ audience: string; rows: [string, string][] } | null>(null);
  const [loading, setLoading] = useState(false);
  const active = useRef<AbortController | null>(null);
  const mine = own && !own.deleted && own.published_fields.length > 0
    ? parseReference(`GENEZIS:${own.visibility}:${own.profile_id}:${own.generation}:${own.version}`)
    : null;

  function clear() {
    active.current?.abort();
    active.current = null;
    setView(null);
    setMessage("");
    setLoading(false);
  }
  useEffect(() => () => active.current?.abort(), []);

  async function read(target: Target | null) {
    clear();
    if (!target) {
      setMessage(ru ? "Вставьте код публикации целиком." : "Paste the complete publication code.");
      return;
    }
    const controller = new AbortController();
    active.current = controller;
    setLoading(true);
    try {
      const { result } = await lookupProfile(tenant, {
        profileId: target.id,
        expectedGeneration: target.generation,
        callerAudience: target.audience,
        signal: controller.signal,
      });
      if (controller.signal.aborted) return;
      if (result.profile_id !== target.id || result.generation !== target.generation ||
          result.version !== target.version || result.visibility !== target.audience ||
          result.uid_active !== true || !Array.isArray(result.published_fields)) throw Error();

      const rows: [string, string][] = [];
      const labels = {
        display_name: ru ? "Отображаемое имя" : "Display name",
        bio: ru ? "О себе" : "About me",
        preferred_badge: ru ? "Значок" : "Badge",
      };
      for (const [key, label] of Object.entries(labels)) {
        if (!result.published_fields.includes(key)) continue;
        if (target.id === own?.profile_id && (!mine || mine.version !== target.version ||
            mine.generation !== target.generation || mine.audience !== target.audience ||
            !own.published_fields.includes(key))) throw Error();
        const value = result.fields[key];
        if (typeof value === "string" && value.trim()) rows.push([label, value]);
      }
      if (!rows.length) throw Error();
      setView({ audience: target.audience, rows });
    } catch {
      if (!controller.signal.aborted)
        setMessage(ru ? "Публикация недоступна. Проверьте проект и актуальность кода."
          : "Publication unavailable. Check the project and use the latest code.");
    } finally {
      if (active.current === controller) {
        active.current = null;
        setLoading(false);
      }
    }
  }

  return (
    <section className="stack-sm" data-testid="published-profile">
      <h3>{ru ? "Опубликованные профили" : "Published profiles"}</h3>
      {mine && (
        <button type="button" className="btn btn-secondary" data-testid="profile-view-published"
          disabled={loading} onClick={() => { setReference(""); void read(mine); }}>
          {ru ? "Посмотреть свою публикацию" : "View my publication"}
        </button>
      )}
      <details onToggle={event => {
        if (!event.currentTarget.open) { clear(); setReference(""); }
      }}>
        <summary style={{ paddingBlock: 12 }}>{ru ? "Открыть по коду" : "Open with a code"}</summary>
        <label>
          {ru ? "Код публикации в этом проекте" : "Publication code for this project"}
          <input className="field-input" data-testid="publication-code" autoComplete="off"
            maxLength={200} spellCheck={false} value={reference}
            onChange={event => { clear(); setReference(event.target.value); }} />
        </label>
        <button type="button" className="btn btn-secondary" data-testid="publication-open"
          disabled={loading || !reference.trim()} onClick={() => void read(parseReference(reference))}>
          {ru ? "Открыть профиль" : "Open profile"}
        </button>
      </details>
      {loading && <p role="status">{ru ? "Проверяем доступ…" : "Checking access…"}</p>}
      {message && <p role="status" data-testid="publication-message">{message}</p>}
      {view && (
        <div className="stack-sm" data-testid="publication-result">
          <strong>{view.audience === "PUBLIC" ? (ru ? "Все" : "Everyone")
            : (ru ? "Участники сообщества" : "Community members")}</strong>
          <dl className="stack-sm" style={{ margin: 0 }}>
            {view.rows.map(([label, value]) => (
              <div key={label}>
                <dt className="text-sm text-muted">{label}</dt>
                <dd dir="auto" style={{ margin: 0, whiteSpace: "pre-wrap" }}>{value}</dd>
              </div>
            ))}
          </dl>
          {mine && !reference && (
            <button type="button" className="btn btn-secondary" data-testid="publication-copy"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(`GENEZIS:${mine.audience}:${mine.id}:${mine.generation}:${mine.version}`);
                  setMessage(ru ? "Код скопирован. Он не даёт дополнительных прав." : "Code copied. It grants no extra access.");
                } catch {
                  setMessage(ru ? "Не удалось скопировать код." : "Could not copy the code.");
                }
              }}>
              {ru ? "Скопировать код публикации" : "Copy publication code"}
            </button>
          )}
          <button type="button" className="btn btn-ghost" onClick={clear}>
            {ru ? "Закрыть просмотр" : "Close view"}
          </button>
        </div>
      )}
    </section>
  );
}
