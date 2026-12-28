import "./S4R6.css";
import "../components/s4.css";
import { useEffect, useRef, useState } from "react";
import { newIdempotencyKey, newRequestId } from "../api/client";
import { ftRequest } from "../api/ftRequest";
import {
  containsHtmlOrForbiddenControl, MAX_OTHER_TEXT_SCALARS, normalizeNfcTrim,
  parseFormText, scalarLength,
} from "../api/onboarding";
import type {
  FormReadResult, OnboardingDraftSaveResult, OnboardingProjectionResult,
  OnboardingSelfProjection, OnboardingStartResult, SourceAnswer, SourceSubmitResult,
} from "../api/types";
import { useSession } from "../state/sessionContext";
import { MemberTickets } from "./MemberTickets";
import { MemberSpaces } from "./MemberSpaces";

type Props = { projectId: string; communityId: string; locale: "ru" | "en" };
type GroupCheck = { status: "PRESENT" | "ABSENT"; checked_at: number };
const checkLifetimeMs = 5 * 60_000;

function GroupStatus({ check, ru, fallback }: {
  check?: GroupCheck | null; ru: boolean; fallback: string;
}) {
  const [, refresh] = useState(0);
  const checkedAt = check && positive(check.checked_at) ? check.checked_at * 1000 : 0;
  const age = Date.now() - checkedAt;
  const fresh = (check?.status === "PRESENT" || check?.status === "ABSENT") &&
    age >= 0 && age < checkLifetimeMs;
  useEffect(() => {
    if (!fresh) return;
    const timer = window.setTimeout(() => refresh(n => n + 1), checkedAt + checkLifetimeMs - Date.now());
    return () => window.clearTimeout(timer);
  }, [checkedAt, fresh]);

  if (!fresh) return <p>{fallback}</p>;
  const date = new Date(checkedAt);
  return <p>
    {check.status === "PRESENT"
      ? (ru ? "На момент проверки вы состояли в группе Telegram." : "You were in the Telegram group at the time of the check.")
      : (ru ? "На момент проверки вы не состояли в группе Telegram." : "You were outside the Telegram group at the time of the check.")}
    <br />
    <small>{ru ? "Проверка владельца" : "Owner check"} · <time dateTime={date.toISOString()}>
      {date.toLocaleString(ru ? "ru-RU" : "en-GB")}
    </time></small>
  </p>;
}

type Action = "read" | "start" | "save" | "submit";
const states = {
  NOT_STARTED: ["Анкета не начата", "Not started"],
  IN_PROGRESS: ["Черновик", "Draft"],
  SUBMITTED: ["Анкета отправлена", "Submitted"],
  EXPIRED: ["Срок заполнения истёк", "Expired"],
};
const positive = (n: number | null): n is number => n !== null && Number.isSafeInteger(n) && n > 0;
const decisions: Record<string, [string, string]> = {
  NOT_ISSUED: ["Решения пока нет.", "No decision yet."],
  PENDING: ["Заявка на рассмотрении.", "Application under review."],
  APPROVED: ["Заявка одобрена.", "Application approved."],
  DECLINED: ["Заявка отклонена.", "Application declined."],
  CANCELLED: ["Заявка отменена.", "Application cancelled."],
  EXPIRED: ["Срок заявки истёк.", "Application expired."],
};

export function ApplicantForm({ projectId, communityId, locale }: Props) {
  const { sessionKey } = useSession();
  if (!sessionKey || !projectId || !communityId)
    return <p role="alert">{locale === "ru" ? "Анкета недоступна." : "Form unavailable."}</p>;
  return <Application key={JSON.stringify([sessionKey, projectId, communityId])}
    projectId={projectId} communityId={communityId} locale={locale} />;
}

function Application({ projectId, communityId, locale }: Props) {
  const ru = locale === "ru";
  const [self, setSelf] = useState<OnboardingSelfProjection & {
    decision_telegram_observation?: string;
    decision_group_check?: GroupCheck | null;
  }>();
  const [form, setForm] = useState<FormReadResult>();
  const [choice, select] = useState("");
  const [other, edit] = useState("");
  const [accepted, accept] = useState(false);
  const [showSupport, toggleSupport] = useState(false);
  const [showSpaces, toggleSpaces] = useState(false);
  const [busy, wait] = useState(true);
  const [error, fail] = useState("");
  const [saved, setSaved] = useState(false);
  const flight = useRef<AbortController | null>(null);
  const selected = form?.choices.find(c => c.choice_id === choice);
  const text = normalizeNfcTrim(other);
  const custom = selected?.kind === "OTHER";
  const valid = !!selected && (!custom || (!!text && scalarLength(text) <= MAX_OTHER_TEXT_SCALARS &&
    !containsHtmlOrForbiddenControl(text)));

  async function run(action: Action) {
    if (flight.current) return;
    const controller = new AbortController();
    flight.current = controller;
    const { signal } = controller;
    wait(true);
    fail("");
    setSaved(false);
    function call<T>(command: string, input: object, expected_version?: number) {
      signal.throwIfAborted();
      return ftRequest<T>("projects", {
        op: "application", project_id: projectId, command,
        request: {
          input, request_id: newRequestId("applicant"),
          ...(expected_version !== undefined && {
            expected_version, idempotency_key: newIdempotencyKey("applicant"),
          }),
        },
      }, signal);
    }
    try {
      let result: OnboardingStartResult | OnboardingDraftSaveResult | SourceSubmitResult | undefined;
      if (action === "start") {
        result = await call<OnboardingStartResult>("CR-04.onboarding.start.v1", { community_id: communityId }, 1);
      } else if (action === "save" || action === "submit") {
        if (self?.state !== "IN_PROGRESS" || !self.submission_id || !positive(self.version) ||
            !form || !valid || (action === "submit" && !accepted)) throw Error();
        const answer: SourceAnswer = { choice_id: choice, ...(custom && { other_text: text }) };
        const input = { submission_id: self.submission_id, form_version: form.version, answer, accepted_rules: accepted };
        result = action === "save"
          ? await call<OnboardingDraftSaveResult>("CR-04.onboarding.draft.save.v1", input, self.version)
          : await call<SourceSubmitResult>("CR-05.source.submit.v1",
              { ...input, rules_version: self.rules_version }, self.version);
        if (result.submission_id !== self.submission_id || result.version !== self.version + 1 ||
            result.state !== (action === "save" ? "IN_PROGRESS" : "SUBMITTED")) throw Error();
      }
      const projection = await call<OnboardingProjectionResult>("CR-04.onboarding.projection.v1",
        { community_id: communityId, view: "SELF" });
      const next = projection.self;
      if (projection.view !== "SELF" || !next || !Object.hasOwn(states, next.state) ||
          (result && (next.submission_id !== result.submission_id || next.version !== result.version ||
            next.state !== result.state))) throw Error();
      let frozen: FormReadResult | undefined;
      if (next.state === "IN_PROGRESS" || next.state === "SUBMITTED") {
        if (!next.submission_id || !positive(next.version) || !positive(next.rules_version) ||
            !positive(next.form_version)) throw Error();
        frozen = await call<FormReadResult>("CR-04.form.read.v1", { submission_id: next.submission_id });
        if (frozen.form_id !== next.form_id || frozen.version !== next.form_version ||
            !frozen.rules_text.trim() || !Array.isArray(frozen.choices) || !frozen.choices.length) throw Error();
      }
      if (signal.aborted) return;
      setSelf(next);
      setForm(frozen);
      select(next.answer?.choice_id ?? "");
      edit(next.answer?.other_text ?? "");
      accept(next.accepted_rules === true);
      setSaved(action === "save");
    } catch (err) {
      if (signal.aborted) return;
      const code = err instanceof Error ? err.message : "";
      if (code === "403" || code === "401") {
        setSelf(undefined);
        setForm(undefined);
        fail(ru ? "Доступ к анкете закрыт." : "Form access denied.");
      } else fail(action === "read"
        ? (ru ? "Не удалось загрузить анкету." : "Could not load the form.")
        : (ru ? "Результат не подтверждён. Обновите статус перед повтором."
          : "Result unconfirmed. Refresh the status before retrying."));
    } finally {
      if (!signal.aborted) {
        flight.current = null;
        wait(false);
      }
    }
  }

  useEffect(() => {
    void run("read");
    return () => {
      flight.current?.abort();
      flight.current = null;
    };
  }, []);

  const parsed = form && parseFormText(form.rules_text);
  const locked = busy || !!error || self?.state !== "IN_PROGRESS";
  const submitted = self?.state === "SUBMITTED";
  const presence = self?.decision_telegram_observation;
  const fields = form && self && <>
      <h2>{parsed?.heading || (ru ? "Анкета вступления" : "Application form")}</h2>
      <small>{ru ? "Версия анкеты" : "Form version"} {form.version} · {ru ? "Правила" : "Rules"} {self.rules_version}</small>
      {parsed?.intro && <p>{parsed.intro}</p>}
      <p style={{ whiteSpace: "pre-wrap" }}>{parsed?.rules_body || form.rules_text}</p>
  </>;
  return <section data-s4r6="" className="at-box s4-panel at-applicant-form stack-sm" style={{ minWidth: 0, overflowWrap: "anywhere" }}>
    {!form && <h2>{ru ? "Анкета вступления" : "Application form"}</h2>}
    {submitted && !error && <div className="r4-card" role="status">
      <strong>{decisions[self.decision_state]?.[ru ? 0 : 1] ??
        (ru ? "Обновите статус, чтобы узнать решение." : "Refresh to see the decision.")}</strong>
      {self.decision_state === "DECLINED" && <p>{ru ? "Уточните причину у администратора сообщества." :
        "Ask the community administrator for the reason."}</p>}
      {self.decision_state === "APPROVED" && <h3>{ru ? "Участие в Telegram" : "Telegram membership"}</h3>}
      {self.decision_state === "APPROVED" && <GroupStatus check={self.decision_group_check} ru={ru}
        fallback={presence === "PRESENT"
        ? (ru ? "Участие в группе подтверждено." : "Group membership confirmed.")
        : presence === "ABSENT"
          ? (ru ? "По последним данным Telegram, вы вне группы. Проверьте доступ в сообществе."
            : "Telegram last reported you outside the group. Check access in Community.")
          : (ru ? "Участие можно проверить в самой группе Telegram. Если вы уже в группе, повторная заявка не нужна."
            : "Check membership in the Telegram group. If you’ve joined, there’s no need to reapply.")} />}
    </div>}
    {self && !submitted && <p role="status">{states[self.state][ru ? 0 : 1]}
      {saved && (ru ? " · Сохранено" : " · Saved")}</p>}
    {error && <p role="alert">{error}</p>}
    {busy && <p role="status">{ru ? "Проверяем данные…" : "Checking…"}</p>}
    {self && (self.state === "NOT_STARTED" || self.state === "EXPIRED") &&
      <button type="button" disabled={busy || !!error} onClick={() => void run("start")}>
        {ru ? "Начать заполнение" : "Start application"}
      </button>}
    {submitted && !error && self.decision_state === "APPROVED" && (
      <details className="at-profile-details" onToggle={e => toggleSupport(e.currentTarget.open)}>
        <summary>{ru ? "Поддержка сообщества" : "Community support"}</summary>
        {showSupport && <MemberTickets projectId={projectId} communityId={communityId} locale={locale} />}
      </details>
    )}
    {submitted && !error && self.decision_state === "APPROVED" && (
      <details className="at-profile-details" onToggle={e => toggleSpaces(e.currentTarget.open)}>
        <summary>{ru ? "Дополнительные разделы" : "Additional sections"}</summary>
        {showSpaces && <MemberSpaces projectId={projectId} communityId={communityId} locale={locale} />}
      </details>
    )}
    {form && self && <>
      {submitted ? <details className="at-profile-details">
        <summary>{ru ? "Правила и отправленная анкета" : "Rules and submitted application"}</summary>
        {fields}
        <strong>{parsed?.question || (ru ? "Ваш ответ" : "Your answer")}</strong>
        <p>{selected ? (custom ? other : selected.label) : (ru ? "Ответ недоступен" : "Answer unavailable")}</p>
        {accepted && <small>{ru ? "Правила приняты" : "Rules accepted"}</small>}
      </details> : <>
      {fields}
      <fieldset className="stack-sm s4-preview" disabled={locked} style={{ minWidth: 0 }}
        onChange={() => setSaved(false)}>
        <legend>{parsed?.question || (ru ? "Выберите ответ" : "Choose an answer")}</legend>
        <small>{ru ? "Обязательный вопрос · один ответ" : "Required · choose one answer"}</small>
        <div className="s4r6-list s4r6-options">{form.choices.map(c => <label key={c.choice_id}>
          <input type="radio" required name={self.submission_id ?? undefined} checked={choice === c.choice_id}
            onChange={() => select(c.choice_id)} /> {c.label}
        </label>)}</div>
        {custom && <label className="s4r6-custom">{ru ? "Свой ответ" : "Your answer"}
          <textarea required aria-invalid={!!other && !valid} value={other} onChange={e => edit(e.currentTarget.value)} />
          <small>{scalarLength(text)} / {MAX_OTHER_TEXT_SCALARS}</small>
          {!!other && !valid && <small role="alert">{!text ? (ru ? "Введите ответ" : "Enter your answer")
            : scalarLength(text) > MAX_OTHER_TEXT_SCALARS ? (ru ? "Сократите ответ" : "Shorten your answer")
            : (ru ? "Уберите разметку и управляющие символы" : "Remove markup and control characters")}</small>}
        </label>}
        <label><input type="checkbox" required checked={accepted} onChange={e => accept(e.currentTarget.checked)} />
          {ru ? " Принимаю правила" : " I accept the rules"}</label>
      </fieldset>
      {self.state === "IN_PROGRESS" && <>
        <small role="status">{!valid ? (ru ? "Укажите ответ" : "Provide an answer") :
          !accepted ? (ru ? "Для отправки примите правила" : "Accept the rules to submit") :
          (ru ? "Можно отправить анкету" : "Ready to submit")}</small>
        <button type="button" disabled={locked || !valid} onClick={() => void run("save")}>
          {ru ? "Сохранить черновик" : "Save draft"}
        </button>
        <button type="button" className="r6-primary" disabled={locked || !valid || !accepted} onClick={() => void run("submit")}>
          {ru ? "Отправить анкету" : "Submit application"}
        </button>
      </>}
      </>}
    </>}
    <button type="button" disabled={busy} onClick={() => void run("read")}>
      {ru ? "Обновить статус" : "Refresh status"}
    </button>
  </section>;
}
