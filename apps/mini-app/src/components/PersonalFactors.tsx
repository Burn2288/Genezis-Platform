import { useEffect, useRef, useState, type FormEvent } from "react";
import { newRequestId } from "../api/client";
import { confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { activeFactors, type ActiveFactor as Row } from "../api/personalFactors";
import { ftRequest } from "../api/ftRequest";
import { useSession } from "../state/sessionContext";
import { useHome } from "../state/homeContext";
import { SafeDialog } from "./SafeDialog";

const begin = "CR-14.assurance.factor.enrollment.begin.v1";
const revoke = "CR-14.assurance.factor.revoke.v1";
const valid = (v: unknown): v is string => typeof v === "string" && !!v.trim() && v.length <= 128;

type Review = {
  command: typeof begin | typeof revoke;
  request: {
    project_id: string; request_id: string; expected_version: number; confirming_factor: string;
    input: { factor_id: string; reason: string } | { admission: { kind: string }; factor_kind: string };
  };
  challenge: Awaited<ReturnType<typeof confirmDevice>>;
};
type Enrollment = { enrollment_id: string; challenge: string; expires_at: number };
type Result = Enrollment & {
  state: string; request_id: string; version: number; reference_id: string; enrollment_version: number;
};

export function PersonalFactors({ ru }: { ru: boolean }) {
  const s = useSession();
  const home = useHome();
  const project = home.activeProject?.project_id;
  if (!s.bridgeInfo.isTelegram || s.runtimeEnvironment !== "pilot" ||
      home.activeProject?.presentation_role !== "OWNER" || home.activeProject.state !== "ACTIVE" ||
      !project?.startsWith("ft-project-") || !s.operatorUI || !s.authenticated || !s.subjectId || !project || home.isOffline ||
      home.lastError || home.viewState !== "READY" || home.homeContext?.subject_id !== s.subjectId ||
      home.homeContext.active_project_id !== project) return null;
  return <Panel key={JSON.stringify([s.sessionKey, s.subjectId, project])}
    ru={ru} subject={s.subjectId} project_id={project} />;
}

function Panel({ ru, subject, project_id }: { ru: boolean; subject: string; project_id: string }) {
  const home = useHome();
  const t = (r: string, e: string) => ru ? r : e;
  const [rows, list] = useState<Row[]>();
  const [help, explain] = useState(false);
  const [linked, setLinked] = useState(false);
  const [selected, selectTarget] = useState("");
  const [review, inspect] = useState<Review>();
  const [enrollment, enroll] = useState<Enrollment>();
  const [busy, wait] = useState(false);
  const [message, show] = useState("");
  const active = useRef<AbortController | null>(null);
  useEffect(() => () => active.current?.abort(), []);
  const reset = () => { selectTarget(""); inspect(undefined); enroll(undefined); show(""); };

  async function run(work: (signal: AbortSignal) => Promise<void>) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    wait(true);
    show("");
    try { await work(controller.signal); }
    catch {
      if (!controller.signal.aborted) {
        reset();
        list(undefined);
        show(t("Результат не подтверждён. Обновите список и проверьте доступ, устройство и фактор.",
          "Result unconfirmed. Refresh the list and check access, device and factor."));
      }
    } finally {
      active.current = null;
      if (!controller.signal.aborted) wait(false);
    }
  }

  function refresh() {
    void run(async signal => {
      list(undefined);
      setLinked(false);
      const factors = await activeFactors(project_id, signal);
      if (signal.aborted) return;
      selectTarget("");
      if (factors.length) {
        const device = await prepareDevice(subject, project_id).catch(() => null);
        if (signal.aborted) return;
        setLinked(!!device?.saved);
      }
      list(factors);
    });
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const data = new FormData(form);
    const field = (key: string) => String(data.get(key) ?? "");
    form.querySelectorAll<HTMLInputElement>('input[type="password"]').forEach(i => { i.value = ""; });
    void run(async signal => {
      if (enrollment) {
        if (Date.now() >= enrollment.expires_at * 1000) throw Error();
        const credential = field("credential");
        const bytes = new TextEncoder().encode(credential).byteLength;
        if (bytes < 16 || bytes > 256) {
          show(t("Введите секрет длиной от 16 до 256 байт в UTF-8.",
            "Enter a credential of 16–256 bytes in UTF-8."));
          return;
        }
        if (credential !== field("repeat")) {
          show(t("Секреты не совпадают. Заполните оба поля заново.",
            "Credentials do not match. Re-enter both fields."));
          return;
        }
        const r = await ftRequest<Result>("commands", { op: "factor_complete", project_id,
          enrollment_id: enrollment.enrollment_id, challenge_response: enrollment.challenge,
          credential }, signal);
        if (signal.aborted || r.enrollment_id !== enrollment.enrollment_id || !valid(r.reference_id) ||
            r.state !== "ACTIVE" || r.version !== 1 || r.enrollment_version !== 2 ||
            rows?.some(f => f.factor_id === r.reference_id)) throw Error();
        reset();
        list(undefined);
        show(t("Фактор подключён · ", "Factor added · ") + r.reference_id);
        return;
      }
      if (!review) {
        const target = field("target");
        const confirming_factor = field("confirming");
        if (target === confirming_factor || !rows?.some(f => f.factor_id === confirming_factor) ||
            (target && !rows.some(f => f.factor_id === target))) throw Error();
        const command = target ? revoke : begin;
        const request = { project_id, request_id: newRequestId("factor"), expected_version: 1,
          confirming_factor, input: target ? { factor_id: target, reason: field("reason") }
            : { admission: { kind: "ADDITIONAL" }, factor_kind: "STRONG_MFA" } };
        const device = await prepareDevice(subject, project_id);
        if (!device.saved || signal.aborted) throw Error();
        const challenge = await confirmDevice(device, command, request);
        if (signal.aborted || challenge.enrolling) throw Error();
        inspect({ command, request, challenge });
        return;
      }
      const { command, request, challenge } = review;
      const proof_id = await proveDevice(challenge.device, command, request, challenge.challenge,
        challenge.expires, () => !signal.aborted);
      if (signal.aborted) return;
      const r = await ftRequest<Result>("commands", { op: "factor_apply", command_id: command,
        request, proof_id, credential: field("credential") }, signal);
      if (signal.aborted || r.request_id !== request.request_id) throw Error();
      reset();
      if ("factor_id" in request.input) {
        if (r.state !== "REVOKED" || r.reference_id !== request.input.factor_id || r.version !== 2) throw Error();
        list(undefined);
        show(t("Фактор отозван · ", "Factor revoked · ") + r.reference_id);
      } else {
        if (r.state !== "PENDING" || r.version !== 1 || !valid(r.enrollment_id) || !valid(r.challenge) ||
            !Number.isSafeInteger(r.expires_at) || r.expires_at * 1000 <= Date.now()) throw Error();
        enroll({ enrollment_id: r.enrollment_id, challenge: r.challenge, expires_at: r.expires_at });
      }
    });
  }

  const heading = t("Факторы подтверждения", "Verification factors");
  const credentialWarning = t(
    "Используйте только тестовые секреты. Никому не передавайте их.",
    "Use test credentials only. Never share them."
  );
  const canRefresh = !review && !enrollment;
  const refreshLabel = rows === undefined
    ? t("Показать действующие факторы", "Show active factors")
    : t("Обновить список факторов", "Refresh factors");

  return <>
    <details className="card stack-sm r4-factors"
      onToggle={event => {
        if (event.currentTarget.open && rows === undefined && !busy && !message) refresh();
      }}
      style={{minWidth:0,overflowWrap:"anywhere"}}>
      <summary style={{paddingBlock:0}}>
        <span style={{
          display:"inline-flex",alignItems:"center",justifyContent:"space-between",
          verticalAlign:"middle",gap:6,width:"calc(100% - 22px)",minHeight:44,
        }}>
          <span style={{minWidth:0,fontSize:15,fontWeight:600}}>
            {heading}
          </span>
          <button type="button" className="r7-icon-action"
            aria-haspopup="dialog" aria-expanded={help}
            aria-label={t("Справка о факторах подтверждения", "Verification factors help")}
            onClick={e => {
              e.preventDefault();
              e.stopPropagation();
              explain(true);
            }}>?</button>
        </span>
      </summary>

      <div style={{
        display:"grid",
        gridTemplateColumns:canRefresh ? "minmax(0,1fr) 44px" : "minmax(0,1fr)",
        gap:8,alignItems:"center",minWidth:0,
      }}>
        <div className="stack-xs" style={{minWidth:0}}>
          {message && <p role="status" style={{margin:0}}>{message}</p>}
          {busy && <p role="status" style={{margin:0}}>
            {t("Проверяем данные…", "Checking details…")}
          </p>}
          {!busy && rows !== undefined && <strong style={{fontSize:14,fontWeight:550}}>
            {rows.length === 0
              ? t("Действующих факторов нет", "No active factors")
              : t("Действующие факторы", "Active factors") + " · " + rows.length}
          </strong>}
          {!busy && !message && rows === undefined && <span className="r6-meta">
            {t("Обновите список, чтобы проверить факторы.",
              "Refresh the list to check your factors.")}
          </span>}
          <small className="r6-meta">
            {t("Проект · ", "Project · ")}
            <bdi>{home.activeProject?.name || project_id}</bdi>
          </small>
        </div>
        {canRefresh && <button type="button" className="r7-icon-action"
          title={refreshLabel} aria-label={refreshLabel}
          disabled={busy} onClick={refresh}>↻</button>}
      </div>

      {!busy && rows?.length === 0 && <p className="r6-meta" style={{margin:0}}>
        {t("Здесь можно подключить только дополнительный фактор. Для этого нужен уже действующий фактор.",
          "Only an additional factor can be enrolled here. An active factor is required.")}
      </p>}

      {!!rows?.length && !linked && <p className="r6-meta" role="status">{t(
        "Для изменения факторов откройте проект на привязанном устройстве в том же браузере.",
        "To change factors, open the project in the same browser on your linked device."
      )}</p>}
      {!!rows?.length && linked && <form className="r4-form" autoComplete="off" onSubmit={submit}>
      <fieldset className="stack-sm" disabled={busy}>
        {enrollment ? <>
          <legend>{t("Новый фактор", "New factor")}</legend>
          <small className="r4-hint" style={{color:"var(--warning,#ffd291)"}}>
            {credentialWarning}
          </small>
          <label>{t("Новый тестовый секрет (16–256 байт)", "New test credential (16–256 bytes)")}
            <input type="password" name="credential" autoComplete="new-password" required maxLength={256} /></label>
          <label>{t("Повторите секрет", "Repeat credential")}<input type="password" name="repeat" autoComplete="new-password" required /></label>
        </> : review ? <>
          <legend>{t("Подтверждение устройством", "Device confirmation")}</legend>
          <strong>{"factor_id" in review.request.input
            ? t("Отозвать фактор ", "Revoke factor ") + review.request.input.factor_id + " · " +
              ({ REPLACED: t("Заменён", "Replaced"), LOST: t("Утрачен", "Lost"),
                 COMPROMISED: t("Скомпрометирован", "Compromised") } as Record<string,string>)[review.request.input.reason]
            : t("Подключить дополнительный фактор", "Add another factor")}</strong>
          <small className="r4-hint" style={{color:"var(--warning,#ffd291)"}}>
            {credentialWarning}
          </small>
          <label>{t("Секрет действующего фактора ", "Active credential for ") + review.request.confirming_factor}
            <input type="password" name="credential" autoComplete="off" required maxLength={256} /></label>
        </> : <>
          <small className="r6-meta">
            {t("Для изменения нужны привязанное устройство и действующий фактор.",
              "Changes require a linked device and an active factor.")}
          </small>
          <label>{t("Действие", "Action")}<select name="target" value={selected} onChange={e => selectTarget(e.target.value)}>
            <option value="">{t("Подключить фактор", "Add factor")}</option>
            {rows.length > 1 && rows.map(f => <option key={f.factor_id} value={f.factor_id}>
              {t("Отозвать ", "Revoke ")}{f.factor_id}</option>)}
          </select></label>
          {selected && <label>{t("Причина отзыва", "Reason for revocation")}<select name="reason">
            <option value="REPLACED">{t("Заменён", "Replaced")}</option>
            <option value="LOST">{t("Утрачен", "Lost")}</option>
            <option value="COMPROMISED">{t("Скомпрометирован", "Compromised")}</option>
          </select></label>}
          {rows.length === 1 && <p>{t("Последний фактор отозвать нельзя.", "The last factor cannot be revoked.")}</p>}
          <label>{t("Подтверждающий фактор (при отзыве выберите другой)", "Confirming factor (choose a different one for revocation)")}
            <select name="confirming" key={selected}>{rows.filter(f => f.factor_id !== selected).map(f => <option key={f.factor_id}>{f.factor_id}</option>)}</select></label>
        </>}
        <button className={review && "factor_id" in review.request.input ? "r4-danger" : "r4-primary"} type="submit">
          {enrollment ? t("Подключить", "Enroll") : review && "factor_id" in review.request.input
            ? t("Подтвердить отзыв", "Confirm revocation") : review ? t("Подтвердить", "Confirm") : t("Продолжить", "Continue")}
        </button>
        {(review || enrollment) && <button type="button" className="r4-secondary" onClick={reset}>{t("Отмена", "Cancel")}</button>}
      </fieldset>
    </form>}
    </details>
    <SafeDialog open={help} title={heading} onClose={() => explain(false)}
      closeLabel={t("Закрыть", "Close")} testId="r82-factor-help">
      <div className="stack-sm" style={{minWidth:0,fontSize:14,overflowWrap:"anywhere"}}>
        <strong>{t("Что это", "What it is")}</strong>
        <p style={{margin:0}}>
          {t("Фактор помогает подтвердить, что важное действие выполняете именно вы.",
            "A verification factor helps confirm that you are the person authorizing a sensitive action.")}
        </p>
        {linked && !!rows?.length && <>
        <strong>{t("Как подключить", "How to add a factor")}</strong>
        <p style={{margin:0}}>
          {t("Обновите список. Выберите «Подключить фактор» и действующий фактор. Подтвердите действие на привязанном устройстве, затем задайте новый тестовый секрет.",
            "Refresh the list. Choose Add factor and an active factor. Confirm on your linked device, then set a new test credential.")}
        </p>
        </>}
        <strong>{t("Если доступ утрачен", "If you lose access")}</strong>
        <p style={{margin:0}}>
          {t("Первичная настройка и восстановление здесь недоступны. Если у вас есть доступ к поддержке проекта, запросите инструкции. Не сообщайте секреты.",
            "Initial setup and recovery are unavailable here. If project support is available to you, ask for guidance. Never share credentials.")}
        </p>
        <small className="r6-meta">
          {t("Для отзыва нужен другой действующий фактор. Последний фактор отозвать нельзя.",
            "Revocation requires another active factor. The last factor cannot be revoked.")}
        </small>
      </div>
    </SafeDialog>
  </>;
}
