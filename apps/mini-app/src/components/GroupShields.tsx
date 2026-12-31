import { useEffect, useRef, useState, type ReactNode } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { decideDetectorReview } from "../api/detectors";
import type { ProtectionViewProps } from "../screens/ProtectionView";
import "./GroupShields.css";

const keys = [
  "spam",
  "flood",
  "language",
  "phrases",
  "bots",
  "links",
  "ads",
  "raid",
] as const;
type Key = (typeof keys)[number];
type ListKey = "words" | "except" | "subjects" | "allow" | "deny" | "urls";
type Mode = "watch" | "soft" | "normal" | "strict" | "custom";
type Module = Record<ListKey, string[]> & {
  enabled: boolean;
  level: Mode;
  reaction: string;
  count: number;
  seconds: number;
  repeats: number;
  duration: number;
  triggers: string[];
  roles: string[];
  links: string;
  newcomers: number;
  confirmed: boolean;
};
type Policy = Record<Key, Module>;
type Hit = {
  reason?: string;
  decided?: number;
  at: number;
  subject: string | null;
  module: Key;
  reasons: string[];
  review: string | null;
  decision?: string;
  action: string;
  duration: number;
  version: number;
  facts?: Record<string, unknown>;
};
type Snapshot = {
  id: string;
  groups: Record<string, string>;
  version: number;
  state_version: number;
  policy: Policy;
  manage: boolean;
  protect: boolean;
  review: boolean;
  log: Hit[];
  checks: number;
  until: number;
  preview?: string;
};
const triggers = [
  "bot",
  "fast",
  "repeat",
  "early_link",
  "burst",
  "rate",
  "violation",
  "declined",
];
const paths = [
  "M4 5h16v14H4z M4 5l8 8 8-8 M17 14v2",
  "M2 7q5-4 10 0t10 0 M2 12q5-4 10 0t10 0 M2 17q5-4 10 0t10 0",
  "M3 4h18v13H9l-6 4z M8 10h8 M12 7v6",
  "M4 4h16v16H4z M8 9h8 M8 14h5",
  "M4 7h16v13H4z M12 7V3 M9 12v2 M15 12v2 M2 12v3 M22 12v3",
  "M9 8l3-3a5 5 0 0 1 7 7l-3 3 M15 16l-3 3a5 5 0 0 1-7-7l3-3 M9 15l6-6",
  "M3 9h6l10-5v16L9 15H3z M6 15l2 5",
  "M12 2l9 4v6q-1 7-9 10-8-3-9-10V6z M12 8v5 M12 16v.2",
];
function defaults(k: Key, mode: Mode): Module {
  const strict = mode === "strict",
    soft = mode === "soft";
  const words =
    k === "ads"
      ? ["купить подписчиков", "buy followers"]
      : k === "language"
        ? ["блядь", "fuck"]
        : [];
  return {
    enabled: false,
    level: mode,
    reaction:
      mode === "watch" || (soft && k === "raid")
        ? "notify"
        : soft
          ? "log"
          : "review",
    count:
      k === "bots"
        ? strict || mode === "watch"
          ? 1
          : soft
            ? 3
            : 2
        : strict
          ? 4
          : soft
            ? 10
            : 6,
    seconds: k === "raid" ? 60 : 10,
    repeats: strict ? 2 : soft ? 5 : 3,
    duration: 900,
    words,
    except: [],
    subjects: [],
    roles: [],
    triggers: [...triggers],
    allow: [],
    deny: [],
    urls: [],
    links: strict ? "external" : "invite",
    newcomers: k === "bots" ? 30 : 0,
    confirmed: false,
  };
}
function initial(): Policy {
  return Object.fromEntries(
    keys.map((k) => [k, defaults(k, "watch")]),
  ) as Policy;
}
const color = {
  off: "#a4a6b4",
  watch: "#75caff",
  soft: "#61d8a6",
  normal: "#ffae60",
  strict: "#ff838c",
  custom: "#bf9dff",
};

function Tags({
  title,
  items,
  onChange,
  ru,
}: {
  title: string;
  items: string[];
  onChange: (v: string[]) => void;
  ru: boolean;
}) {
  const [raw, set] = useState("");
  const add = () => {
    if (raw.trim()) {
      onChange([...new Set([...items, raw.trim()])]);
      set("");
    }
  };
  return (
    <div>
      <label>
        {title}
        <input
          value={raw}
          maxLength={180}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              add();
            }
          }}
          onChange={(e) => set(e.target.value)}
        />
      </label>
      <button
        type="button"
        disabled={!raw.trim() || items.length >= 64}
        onClick={add}
      >
        {ru ? "Добавить" : "Add"}
      </button>
      {items.map((s) => (
        <button
          type="button"
          key={s}
          onClick={() => onChange(items.filter((x) => x !== s))}
        >
          {s} ×
        </button>
      ))}
    </div>
  );
}

export function GroupShields({
  activeTenantId: tenant,
  locale,
  advanced,
  onGoModeration,
  onGoRules,
}: ProtectionViewProps & { advanced: ReactNode }) {
  const ru = locale === "ru",
    t = (a: string, b: string) => (ru ? a : b);
  const names = ru
    ? [
        "Антиспам",
        "Антифлуд",
        "Антимат",
        "Запрещённые выражения",
        "Противодействие ботам",
        "Защита от ссылок",
        "Защита от рекламы",
        "Защита от рейдов",
      ]
    : [
        "Anti-spam",
        "Flood control",
        "Profanity",
        "Blocked phrases",
        "Bot protection",
        "Links",
        "Advertising",
        "Raid protection",
      ];
  const descriptions = ru
    ? [
        "Серии сообщений, копии и фразы",
        "Частота и повторы за интервал",
        "Слова из словаря группы",
        "Ваши фразы в тексте и подписях",
        "Сочетание наблюдаемых признаков",
        "Домены, приглашения и новые участники",
        "Рекламные фразы из вашего списка",
        "Всплеск входов разных участников",
      ]
    : [
        "Bursts, copies and phrases",
        "Rate and repeats in a time window",
        "Group dictionary",
        "Phrases in messages and captions",
        "Observed signals together",
        "Domains, invites and recent joins",
        "Promotional phrases",
        "Distinct members joining in a burst",
      ];
  const modes = {
    off: t("Отключено", "Off"),
    watch: t("Наблюдение", "Watch"),
    soft: t("Мягкий", "Soft"),
    normal: t("Стандартный", "Standard"),
    strict: t("Строгий", "Strict"),
    custom: t("Индивидуальный", "Custom"),
  };
  const labels: Record<string, string> = {
    bot: t("Telegram сообщает, что это бот", "Telegram bot flag"),
    fast: t("Быстрое первое сообщение", "Fast first message"),
    repeat: t("Повторы", "Repeated text"),
    early_link: t("Ссылка после входа", "Early link"),
    burst: t("Массовый вход", "Join burst"),
    rate: t("Частые сообщения", "High rate"),
    violation: t("Подтверждённое нарушение", "Confirmed violation"),
    declined: t("Проверка отклонена", "Declined entry"),
    joined: t("Вступление", "Joined"),
    messages: t("Сообщения", "Messages"),
    copies: t("Копии", "Copies"),
    joins: t("Входы", "Joins"),
    member: t("Участие в проекте", "Project membership"),
    form: t("Анкета", "Questionnaire"),
    verification: t("Проверка", "Verification"),
  };
  const reactions: Record<string, string> = {
    log: t("Записать событие", "Log only"),
    notify: t("Уведомить в очереди модераторов", "Notify in moderator queue"),
    review: t("На ручное рассмотрение", "Manual review"),
    check: t("Предложить проверку", "Suggest verification"),
    warn: t("Предложить предупреждение", "Suggest warning"),
    restrict: t("Предложить ограничение", "Suggest restriction"),
    exclude: t("Предложить исключение", "Suggest removal"),
  };
  const [discard, askDiscard] = useState(false);
  const [data, setData] = useState<Snapshot>(),
    [policy, setPolicy] = useState(initial),
    [page, open] = useState<Key | "history" | "exceptions" | "tools">();
  const [mode, choose] = useState<Mode>("custom"),
    [busy, setBusy] = useState(false),
    [error, fail] = useState(""),
    [notice, say] = useState("");
  const [sample, text] = useState(""),
    [match, result] = useState(""),
    [reason, explain] = useState("");
  const lock = useRef(false);
  const [now, clock] = useState(Date.now());
  const id = data?.id;
  const message = t("Недостаточно данных", "Insufficient data");
  const name = (k: Key) => names[keys.indexOf(k)];
  const api = async (resource?: string, extra: Record<string, unknown> = {}) =>
    (
      await callContract<Snapshot>("CR-18.detectors.projection.v1", {
        request_id: newRequestId("protect"),
        scope: { kind: "TENANT", tenant_id: tenant },
        input: { shields: true, resource_id: resource, ...extra },
      })
    ).result;
  async function refresh(resource?: string) {
    const snap = await api(resource);
    setData(snap);
    askDiscard(false);
    setPolicy(snap.id && snap.version ? snap.policy : initial());
    clock(Date.now());
  }
  async function run(fn: () => Promise<void>) {
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    fail("");
    say("");
    try {
      await fn();
    } catch (e) {
      const status = (e as { httpStatus?: number })?.httpStatus;
      if (status === 403 || status === 404) {
        setData(undefined);
        setPolicy(initial());
        text("");
        explain("");
        result("");
        open(undefined);
      }
      fail(
        status === 409
          ? t(
              "Настройки изменились. Вернитесь к списку и обновите группу.",
              "Settings changed. Return to the list and refresh.",
            )
          : status === 403
            ? t("Нет прав на операцию.", "Access denied.")
            : t(
                "Ответ не получен или параметры отклонены. Проверьте поля и обновите данные.",
                "No confirmation or invalid values. Check fields and refresh.",
              ),
      );
    } finally {
      lock.current = false;
      setBusy(false);
    }
  }
  useEffect(() => {
    void run(() => refresh());
  }, []);
  useEffect(() => {
    if (!data?.until) return;
    const timer = setTimeout(
      () => clock(Date.now()),
      Math.max(0, data.until * 1000 - Date.now() + 50),
    );
    return () => clearTimeout(timer);
  }, [data?.until]);
  const savedScroll = useRef(0);
  function go(k?: typeof page) {
    if (!page) savedScroll.current = window.scrollY;
    const y = k ? 0 : savedScroll.current;
    requestAnimationFrame(() => window.scrollTo({top:y, behavior:"instant"}));
    askDiscard(false);
    open(k);
    result("");
    text("");
    choose("custom");
    fail("");
    say("");
    explain("");
  }
  const k =
    page && page !== "history" && page !== "exceptions" && page !== "tools"
      ? page
      : undefined;
  const m = k ? policy[k] : undefined;
  const can = (x: Key) =>
    !!data?.manage && (!["bots", "raid"].includes(x) || data.protect);
  const saved = data?.version ? data.policy : initial();
  const dirty = JSON.stringify(saved) !== JSON.stringify(policy);
  const unsatisfied =
    m &&
    k &&
    m.enabled &&
    ((["ads", "phrases", "language"].includes(k) && !m.words.length) ||
      (k === "bots" && m.count > m.triggers.length));
  function edit(patch: Partial<Module>) {
    if (!k || !m) return;
    askDiscard(false);
    result("");
    say("");
    setPolicy({
      ...policy,
      [k]: {
        ...m,
        ...patch,
        level: "custom",
        confirmed: patch.confirmed ?? false,
      },
    });
  }
  async function save(p: Policy) {
    await run(async () => {
      const res = await callContract<{ version: number }>(
        "CR-18.detectors.policy.update.v1",
        {
          request_id: newRequestId("shield"),
          scope: { kind: "TENANT", tenant_id: tenant },
          input: { shields: true, resource_id: id, policy: p },
          expected_version: data!.version,
          idempotency_key: newIdempotencyKey("shield"),
        },
        { mutation: true },
      );
      if (res.result.version !== data!.version + 1) throw Error();
      await refresh(id);
      say(t("Сохранено", "Saved"));
      choose("custom");
    });
  }
  function template() {
    const next = { ...policy };
    for (const x of keys) {
      if (!can(x)) continue;
      const prev = next[x],
        base = defaults(x, mode);
      next[x] = {
        ...base,
        words: prev.words,
        except: prev.except,
        subjects: prev.subjects,
        roles: prev.roles,
        allow: prev.allow,
        deny: prev.deny,
        urls: prev.urls,
        enabled:
          !["language", "phrases", "ads"].includes(x) || !!prev.words.length,
      };
    }
    void save(next);
  }
  const back = (
    <button
      type="button"
      data-r4-back
      className="r4-back r7-back"
      aria-label={t("Назад", "Back")}
      disabled={busy}
      onClick={() => {
        if (dirty && !discard) {
          askDiscard(true);
          return;
        }
        setPolicy(saved);
        go();
      }}
    >
      ‹
    </button>
  );
  const title = k
    ? name(k)
    : page === "history"
      ? t("История срабатываний", "Trigger history")
      : page === "exceptions"
        ? t("Исключения", "Exceptions")
        : t("Защита", "Protection");
  if (page === "tools")
    return (
      <>
        {back}
        {advanced}
      </>
    );
  function card(x: Key, i: number) {
    const a = policy[x],
      state = a.enabled ? a.level : "off";
    return (
      <article className="g85-card" key={x}>
        <button
          className="g85-open"
          disabled={busy}
          type="button"
          onClick={() => go(x)}
        >
          <svg
            width="24"
            height="24"
            viewBox="0 0 24 24"
            fill="none"
            stroke={color[state]}
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d={paths[i]} />
          </svg>
          <strong>{name(x)}</strong>
          <small
            style={{
              color: color[state],
              display: "flex",
              gap: 4,
              alignItems: "center",
            }}
          >
            <svg
              aria-hidden="true"
              width="14"
              height="16"
              viewBox="0 0 16 18"
              fill="currentColor"
            >
              <path d="M8 1 15 4v4c0 4-3 7-7 9-4-2-7-5-7-9V4Z" />
            </svg>
            {modes[state]}
          </small>
          <small className="g85-info">{descriptions[i]}</small>
        </button>
        <button
          role="switch"
          type="button"
          className="g85-switch"
          aria-label={name(x)}
          aria-checked={a.enabled}
          disabled={busy || !can(x)}
          onClick={() => {
            if (
              !a.enabled &&
              ["language", "phrases", "ads"].includes(x) &&
              !a.words.length
            ) {
              go(x);
              fail(
                t(
                  "Добавьте выражение перед включением.",
                  "Add a phrase to enable.",
                ),
              );
              return;
            }
            void save({ ...policy, [x]: { ...a, enabled: !a.enabled } });
          }}
        />
      </article>
    );
  }
  const history = (data?.log ?? [])
    .filter((e) => !k || e.module === k)
    .reverse();
  const list = (field: ListKey, label: string) =>
    m && (
      <Tags
        key={field}
        title={label}
        items={m[field]}
        ru={ru}
        onChange={(xs) => edit({ [field]: xs })}
      />
    );
  const number = (
    field: "count" | "seconds" | "duration" | "repeats" | "newcomers",
    label: string,
    min: number,
    max: number,
  ) =>
    m && (
      <label>
        {label}
        <input
          required
          type="number"
          min={min}
          max={max}
          value={m[field] || (min === 0 ? 0 : "")}
          placeholder="0"
          onChange={(e) => edit({ [field]: Number(e.target.value) })}
        />
      </label>
    );
  const toggle = (field: "roles" | "triggers", v: string, label: string) =>
    m && (
      <label key={v}>
        <input
          type="checkbox"
          checked={m[field].includes(v)}
          onChange={(e) =>
            edit({
              [field]: e.target.checked
                ? [...m[field], v]
                : m[field].filter((x) => x !== v),
            })
          }
        />{" "}
        {label}
      </label>
    );
  const decisions: Record<string, string> = {
    PENDING: t("На проверке", "Pending"),
    CONFIRMED: t("Подтверждено", "Confirmed"),
    FALSE_POSITIVE: t("Ложное срабатывание", "False positive"),
  };
  const journal = (
    <div className="r6-stack">
      <h3>
        {t("Журнал решений", "Decision log")} · {history.length}
      </h3>
      {!history.length && (
        <p>{t("Срабатываний пока нет", "No triggers yet")}</p>
      )}
      {history.some((e) => e.decision === "PENDING") && data?.review && (
        <label>
          {t("Основание решения", "Decision reason")}
          <input
            maxLength={200}
            disabled={busy}
            value={reason}
            onChange={(e) => explain(e.target.value)}
          />
        </label>
      )}
      {history.map((e, i) => (
        <article className="at-box" key={e.review ?? i}>
          <strong>
            {name(e.module)} · {e.subject ?? t("Группа", "Group")}
          </strong>
          <p>
            {new Date(e.at * 1000).toLocaleString(locale)} ·{" "}
            {e.reasons
              .map((x) =>
                e.module === "bots" ||
                e.module === "raid" ||
                e.module === "flood"
                  ? (labels[x] ?? x)
                  : x,
              )
              .join(", ")}
          </p>
          <small>
            {reactions[e.action]} {e.action === "restrict" && e.duration + " s"}{" "}
            · {e.decision && decisions[e.decision]} · v{e.version}
          </small>
          {e.reason && (
            <p>
              {e.reason} ·{" "}
              {e.decided && new Date(e.decided).toLocaleString(locale)}
            </p>
          )}
          {e.facts && (
            <details>
              <summary>{t("Признаки", "Signals")}</summary>
              {Object.entries(e.facts).map(([a, b]) => (
                <p key={a}>
                  {labels[a]} ·{" "}
                  {b == null
                    ? message
                    : a === "joined"
                      ? new Date(Number(b) * 1000).toLocaleString(locale)
                      : typeof b === "boolean"
                        ? b
                          ? t("Да", "Yes")
                          : t("Нет", "No")
                        : String(b)}
                </p>
              ))}
            </details>
          )}
          {e.review &&
            e.decision === "PENDING" &&
            data?.review &&
            (["CONFIRMED", "FALSE_POSITIVE"] as const).map((decision) => (
              <button
                key={decision}
                disabled={dirty || busy || !reason.trim()}
                onClick={() =>
                  void run(async () => {
                    await decideDetectorReview(tenant, {
                      reviewItemId: e.review!,
                      resourceId: id,
                      decision,
                      reason,
                      expectedVersion: data.state_version,
                    });
                    await refresh(id);
                    explain("");
                  })
                }
              >
                {decisions[decision]}
              </button>
            ))}
        </article>
      ))}
    </div>
  );
  return (
    <section className="g85 r6-stack" aria-busy={busy}>
      <header>
        <h1>{page && back}{title}</h1>
        <button
          disabled={busy || dirty}
          onClick={() => void run(() => refresh(id))}
          aria-label={t("Обновить", "Refresh")}
        >
          ↻
        </button>
      </header>
      {discard && dirty && (
        <p role="alert">
          {t(
            "Есть несохранённые изменения. Нажмите «Назад» ещё раз, чтобы отменить их.",
            "Unsaved changes. Press Back again to discard them.",
          )}
        </p>
      )}
      {busy && <small role="status">{t("Обработка…", "Working…")}</small>}
      {error && <p role="alert">{error}</p>}
      {notice && <p role="status">{notice}</p>}
      {data && !id && (
        <p>
          {t(
            "Нет доступных групп. Подключите и подтвердите группу проекта.",
            "No groups available. Connect and verify a project group.",
          )}
        </p>
      )}
      {data && id && (
        <>
          <label>
            {t("Группа", "Group")}
            <select
              value={id}
              disabled={busy || dirty}
              onChange={(e) => {
                const next = e.target.value;
                void run(async () => {
                  await refresh(next);
                  go();
                });
              }}
            >
              {Object.entries(data.groups).map(([v, label]) => (
                <option key={v} value={v}>
                  {label || v}
                </option>
              ))}
            </select>
          </label>
          {!data.manage && <small>{t("Только просмотр", "Read only")}</small>}
          {data.until * 1000 > now && (
            <p role="status">
              {t("Усиленные уведомления до", "Extended alerts until")}{" "}
              {new Date(data.until * 1000).toLocaleString(locale)}
            </p>
          )}
          {!page && (
            <>
              <div className="at-box r6-stack">
                <label>
                  {t("Шаблон защиты", "Protection preset")}
                  <select
                    disabled={busy || !data.manage}
                    value={mode}
                    onChange={(e) => choose(e.target.value as Mode)}
                  >
                    {(["custom", "soft", "normal", "strict"] as const).map(
                      (v) => (
                        <option key={v} value={v}>
                          {modes[v]}
                        </option>
                      ),
                    )}
                  </select>
                </label>
                {mode === "custom" ? (
                  <small>
                    {t(
                      "Откройте карточку для настройки. Переключатель сразу сохраняет состояние.",
                      "Open a card to configure. Switches save immediately.",
                    )}
                  </small>
                ) : (
                  <>
                    <p>
                      {mode === "soft"
                        ? t(
                            "Запись в журнал. Порог 10 сообщений за 10 с, 5 повторов, 3 признака бота.",
                            "Log only. 10 messages in 10 s, 5 copies, 3 bot signals.",
                          )
                        : mode === "normal"
                          ? t(
                              "Ручная проверка. 6 сообщений за 10 с, 3 повтора, 2 признака бота.",
                              "Review. 6 messages in 10 s, 3 copies, 2 bot signals.",
                            )
                          : t(
                              "Ручная проверка внешних ссылок. 4 сообщения за 10 с, 2 повтора, 1 признак бота.",
                              "Review external links. 4 messages in 10 s, 2 copies, 1 bot signal.",
                            )}
                    </p>
                    <p role="alert">
                      {t(
                        "Будут включены доступные модули с заполненными условиями. Индивидуальные пороги, реакции и выбор признаков заменятся. Словари и исключения сохранятся. Автоматических наказаний нет.",
                        "Enables configurable modules with conditions. Replaces custom thresholds, reactions and triggers. Keeps dictionaries and exceptions. No automatic penalties.",
                      )}
                    </p>
                    <button
                      className="r4-primary"
                      disabled={busy}
                      onClick={template}
                    >
                      {t("Заменить настройки", "Replace settings")}
                    </button>
                  </>
                )}
              </div>
              <div className="g85-grid">{keys.slice(0, 6).map(card)}</div>
              {keys.slice(6).map((x, i) => card(x, i + 6))}
              <button onClick={() => go("exceptions")}>
                {t("Исключения", "Exceptions")} ›
              </button>
              <button onClick={() => go("history")}>
                {t("История срабатываний", "Trigger history")} ·{" "}
                {data.log.filter((e) => e.decision === "PENDING").length}{" "}
                {t("на проверке", "pending")} ›
              </button>
            </>
          )}
          {page === "history" && journal}
          {page === "exceptions" &&
            keys.map((x) => (
              <button key={x} onClick={() => go(x)}>
                {name(x)} ·{" "}
                {policy[x].subjects.length +
                  policy[x].roles.length +
                  policy[x].except.length +
                  policy[x].allow.length +
                  policy[x].urls.length}{" "}
                ›
              </button>
            ))}
          {k && m && (
            <>
              <div className="at-box">
                <strong style={{ color: color[m.enabled ? m.level : "off"] }}>
                  {m.enabled ? modes[m.level] : modes.off}
                </strong>
                <p>{descriptions[keys.indexOf(k)]}</p>
                <details>
                  <summary>{t("Как это работает", "How it works")}</summary>
                  {k === "raid"
                    ? t(
                        "Считаются разные участники. После порога записи других фильтров временно попадают в очередь до истечения срока. Решение относится к группе.",
                        "Counts distinct arrivals. Logged signals temporarily enter the queue until expiry. A raid concerns the group.",
                      )
                    : k === "links"
                      ? t(
                          "Точное исключение важнее запрета домена. Затем проверяются разрешённые домены и условия входа. Домены включают поддомены.",
                          "Exact exceptions override blocked domains. Then allowed domains and recent joins are checked. Domains include subdomains.",
                        )
                      : k === "bots"
                        ? t(
                            "Для сигнала нужны разные выбранные признаки. Фото, молчание, язык и номер аккаунта не используются. История ограничена событиями группы.",
                            "Requires distinct selected signals. Photo, silence, language and account number are excluded. Only group activity is available.",
                          )
                        : t(
                            "Учитываются только поступившие события. Поиск выражений без учёта регистра по части текста. Временные окна используют до 2048 последних событий за сутки.",
                            "Only received events count. Phrases match case-insensitive substrings. Windows use up to 2048 recent events within one day.",
                          )}
                </details>
              </div>
              {k === "bots" && (
                <div className="at-box">
                  <p>
                    {t("Проверено событий", "Events checked")} · {data.checks}
                  </p>
                  <p>
                    {t(
                      "Участники с сигналами в журнале",
                      "Flagged members in log",
                    )}{" "}
                    ·{" "}
                    {[
                      ...new Set(
                        history
                          .filter((e) => e.decision !== "FALSE_POSITIVE")
                          .map((e) => e.subject),
                      ),
                    ].join(", ") || message}
                  </p>
                  <small>
                    {t(
                      "Регистрация, первое появление в GENEZIS, фото профиля",
                      "Registration, first seen in GENEZIS, profile photo",
                    )}{" "}
                    · {message}
                  </small>
                </div>
              )}
              <form
                className="r4-form r6-stack"
                onSubmit={(e) => {
                  e.preventDefault();
                  void save(policy);
                }}
              >
                <fieldset disabled={busy || !can(k)}>
                  <label>
                    <input
                      type="checkbox"
                      checked={m.enabled}
                      onChange={(e) => edit({ enabled: e.target.checked })}
                    />{" "}
                    {t("Включить", "Enable")}
                  </label>
                  {["flood", "spam", "raid", "bots"].includes(k) && (
                    <>
                      {number(
                        "count",
                        k === "raid"
                          ? t("Вступления", "Joins")
                          : k === "bots"
                            ? t(
                                "Чувствительность · минимум признаков",
                                "Sensitivity · minimum signals",
                              )
                            : t("Сообщения", "Messages"),
                        k === "bots" ? 1 : 2,
                        k === "bots" ? 8 : 128,
                      )}
                      {number(
                        "seconds",
                        t("Интервал, с", "Window, s"),
                        1,
                        3600,
                      )}
                      {k !== "raid" &&
                        number(
                          "repeats",
                          k === "bots"
                            ? t(
                                "Порог повторов, входов и частоты",
                                "Repeat, join and rate threshold",
                              )
                            : t("Одинаковые сообщения", "Identical messages"),
                          2,
                          128,
                        )}
                    </>
                  )}
                  {k === "bots" && (
                    <>
                      <strong>{t("Признаки", "Signals")}</strong>
                      {triggers.map((v) => toggle("triggers", v, labels[v]))}
                    </>
                  )}
                  {k === "links" && (
                    <>
                      <label>
                        {t("Ссылки", "Links")}
                        <select
                          value={m.links}
                          onChange={(e) => edit({ links: e.target.value })}
                        >
                          <option value="allow">
                            {t(
                              "Разрешить, кроме запрещённых",
                              "Allow except blocked",
                            )}
                          </option>
                          <option value="external">
                            {t(
                              "Внешние ссылки на проверку",
                              "Flag external links",
                            )}
                          </option>
                          <option value="invite">
                            {t(
                              "Приглашения Telegram на проверку",
                              "Flag Telegram invites",
                            )}
                          </option>
                        </select>
                      </label>
                      {list(
                        "allow",
                        t("Разрешённые домены", "Allowed domains"),
                      )}
                      {list("deny", t("Запрещённые домены", "Blocked domains"))}
                      {list(
                        "urls",
                        t("Точные исключения", "Exact link exceptions"),
                      )}
                    </>
                  )}
                  {["links", "bots"].includes(k) &&
                    number(
                      "newcomers",
                      t(
                        "После входа, с · 0 отключает окно",
                        "After joining, s · 0 disables window",
                      ),
                      0,
                      86400,
                    )}
                  {["spam", "ads", "phrases", "language"].includes(k) && (
                    <>
                      {list("words", t("Словарь", "Dictionary"))}
                      {list(
                        "except",
                        t("Исключения по тексту", "Text exceptions"),
                      )}
                    </>
                  )}
                  <details>
                    <summary>{t("Исключения", "Exceptions")}</summary>
                    {list(
                      "subjects",
                      t("ID участника проекта", "Project subject ID"),
                    )}
                    {["Owner", "Admin", "Moderator", "Member"].map((v, i) =>
                      toggle(
                        "roles",
                        v,
                        ru
                          ? [
                              "Владелец",
                              "Администратор",
                              "Модератор",
                              "Участник",
                            ][i]
                          : v,
                      ),
                    )}
                  </details>
                  {k === "flood" && onGoRules && (
                    <small>
                      {t(
                        "Групповые всплески по опубликованным правилам F-21 направляются на проверку без указания виновного.",
                        "Published F-21 group burst rules request review without attributing blame.",
                      )}
                    </small>
                  )}
                  <label>
                    {t("Реакция", "Reaction")}
                    <select
                      value={m.reaction}
                      onChange={(e) => edit({ reaction: e.target.value })}
                    >
                      {Object.entries(reactions)
                        .filter(
                          ([v]) =>
                            k !== "raid" || ["notify", "review"].includes(v),
                        )
                        .map(([v, l]) => (
                          <option key={v} value={v}>
                            {l}
                          </option>
                        ))}
                    </select>
                  </label>
                  {(k === "raid" || m.reaction === "restrict") &&
                    number("duration", t("Срок, с", "Duration, s"), 60, 86400)}
                  <small>
                    {t(
                      "Уведомления отображаются в очереди защиты. Меры применяются отдельно в модерации.",
                      "Alerts appear in the protection queue. Apply measures separately in moderation.",
                    )}
                  </small>
                  {["restrict", "exclude"].includes(m.reaction) && (
                    <label>
                      <input
                        required
                        type="checkbox"
                        checked={m.confirmed}
                        onChange={(e) => edit({ confirmed: e.target.checked })}
                      />
                      {t(
                        "Подтверждаю критерии для рекомендации. Решение принимает модератор.",
                        "Confirm the recommendation criteria. A moderator decides.",
                      )}
                    </label>
                  )}
                  {k === "bots" && m.count > m.triggers.length && (
                    <p role="alert">
                      {t(
                        "Выберите больше признаков или уменьшите порог.",
                        "Select more signals or lower the threshold.",
                      )}
                    </p>
                  )}
                  {unsatisfied && k !== "bots" && (
                    <p role="alert">
                      {t(
                        "Добавьте хотя бы одно выражение.",
                        "Add at least one phrase.",
                      )}
                    </p>
                  )}
                  <button
                    className="r4-primary"
                    disabled={!dirty || !!unsatisfied}
                  >
                    {t("Сохранить", "Save")}
                  </button>
                </fieldset>
              </form>
              {["links", "spam", "language", "phrases", "ads"].includes(k) && (
                <div className="at-box r6-stack">
                  <label>
                    {t("Пример без отправки в группу", "Test without posting")}
                    <textarea
                      value={sample}
                      maxLength={1000}
                      onChange={(e) => {
                        text(e.target.value);
                        result("");
                      }}
                    />
                  </label>
                  <button
                    disabled={busy || !sample.trim()}
                    onClick={() =>
                      void run(async () => {
                        const r = await api(id, { module: k, sample, policy });
                        result(
                          r.preview
                            ? t("Совпадение · ", "Match · ") + r.preview
                            : t("Совпадений по тексту нет", "No text match"),
                        );
                      })
                    }
                  >
                    {t("Проверить текст", "Test text")}
                  </button>
                  <output>{match}</output>
                </div>
              )}
              {journal}
            </>
          )}
        </>
      )}
      {!page && (
        <>
          <button disabled={busy} onClick={() => go("tools")}>
            {t(
              "Детекторы и временная защита",
              "Detectors and temporary protection",
            )}{" "}
            ›
          </button>
          {onGoModeration && (
            <button onClick={onGoModeration}>
              {t("Модерация", "Moderation")} ›
            </button>
          )}
          {onGoRules && (
            <button onClick={onGoRules}>
              {t("Правила автоматизации", "Automation rules")} ›
            </button>
          )}
        </>
      )}
    </section>
  );
}
