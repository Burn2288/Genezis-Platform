import { useEffect, useRef, useState } from "react";
import type { PersonalProject } from "../api/ftProjects";
import { listBindings, readResources } from "../api/management";
import { commitMigrationPlan, transitionMigration, type MigrationPlanListItem, type MigrationDevice, fetchMigrationProjection, previewMigrationPlan, type MigrationProjectionResult, type MigrationPlanPreviewResult } from "../api/migration";
import { MigrationCohortList } from "../components/MigrationCohortList";
import { isApiError } from "../api/client";

type Props = {
  project: PersonalProject;
  subjectId: string;
  locale: "ru" | "en";
  resourceId?: string;
};

type Group = { id: string; label: string; epoch: number };

export function PersonalMigrationView(props: Props) {
  const { project, subjectId, resourceId, locale } = props;
  if (!subjectId.trim() || !project.project_id.trim() || !project.community_id.trim() ||
      project.state !== "ACTIVE" || project.links_stale || (resourceId !== undefined && !resourceId.trim())) {
    return <p role="status">{locale === "ru" ? "Проверьте подключение проекта и группы."
      : "Check the project and group connection."}</p>;
  }
  return <MigrationGroups {...props} key={JSON.stringify([subjectId, project.project_id,
    project.community_id, project.version, resourceId])} />;
}

function MigrationGroups({ project, subjectId, resourceId, locale }: Props) {
  const ru = locale === "ru";
  const { project_id: tenant, community_id: community } = project;
  const [groups, setGroups] = useState<Group[] | null>(null);
  const [selected, select] = useState(resourceId ?? "");
  const [failed, fail] = useState(false);
  const [revision, reload] = useState(0);

  useEffect(() => {
    let current = true;
    Promise.all([readResources(tenant), listBindings(tenant)]).then(([resources, bindings]) => {
      if (!current) return;
      const connected = new Map<string, number>();
      for (const binding of bindings.result.items.filter(b =>
        b.project_id === tenant && b.binding_state === "ACTIVE" && b.binding_id?.trim() &&
        b.bot_id?.trim() && b.custody_receipt_id?.trim() &&
        Number.isSafeInteger(b.binding_epoch) && b.binding_epoch > 0 &&
        Number.isSafeInteger(b.credential_epoch) && b.credential_epoch > 0
      )) {
        const id = binding.primary_resource_id;
        connected.set(id, Math.max(binding.binding_epoch, connected.get(id) ?? 0));
      }
      const available = resources.result.items.filter(r =>
        r.community_id === community && r.resource_type === "GROUP" &&
        (r.state === "VERIFIED" || r.state === "ACTIVE") && r.is_administrator === true &&
        /^-[1-9][0-9]*$/.test(r.provider_chat_id ?? "") && r.resource_id?.trim() &&
        connected.has(r.resource_id) && (!resourceId || r.resource_id === resourceId)
      ).map(r => ({ id: r.resource_id, label: r.name || r.resource_id, epoch: connected.get(r.resource_id)! }));
      if (new Set(available.map(g => g.id)).size !== available.length) throw new Error("AMBIGUOUS_GROUP");
      setGroups(available);
    }).catch(() => { if (current) fail(true); });
    return () => { current = false; };
  }, [tenant, community, resourceId, revision]);

  const group = groups?.find(g => g.id === selected);
  return <section className="card stack-md" style={{ minWidth: 0, overflowWrap: "anywhere" }}>
    <h2>{ru ? "Оформление существующих участников" : "Existing member onboarding"}</h2>
    {failed ? <p role="alert">{ru ? "Не удалось проверить группы." : "Could not verify groups."}</p>
      : !groups ? <p role="status">{ru ? "Проверяем группы…" : "Checking groups…"}</p>
      : !groups.length ? <p role="status">{ru ? "Нет доступных подтверждённых групп с активной привязкой."
        : "No verified groups with an active binding available."}</p>
      : !resourceId && <label className="field-group stack-xs">{ru ? "Группа" : "Group"}
        <select className="select" data-testid="migration-group" value={group?.id ?? ""}
          onChange={e => select(e.target.value)} style={{ maxWidth: "100%" }}>
          <option value="">{ru ? "Выберите группу" : "Select a group"}</option>
          {groups.map(g => <option key={g.id} value={g.id}>{g.label} · {g.id}</option>)}
        </select>
      </label>}
    <button className="btn touch-target" type="button" disabled={!failed && !groups}
      onClick={() => { fail(false); setGroups(null); reload(n => n + 1); }}>
      {ru ? "Обновить группы и охват" : "Refresh groups and coverage"}
    </button>
    {group && <GroupCoverage key={group.id} {...{ tenant, subjectId, community, group, ru }} />}
  </section>;
}

type ProgressProjection = MigrationProjectionResult & {
  committed_position?: {
    migration_id: string;
    version: number;
    ordinal: number;
    recorded_at: string;
  } | null;
};

// Only report observations belonging to the selected group. A missing resource
// or inconsistent snapshot cannot establish even a zero count.
function checkedCoverage(data: ProgressProjection, tenant: string, community: string, id: string) {
  const resource = data.resources[0];
  const summary = data.coverage_summary;
  if (data.tenant_id !== tenant || data.community_id !== community ||
      !Array.isArray(data.permitted_actions) || !data.permitted_actions.includes("migration.read") ||
      data.resources.length !== 1 || resource.resource_id !== id || resource.tenant_id !== tenant ||
      resource.community_id !== community || !["SUPERGROUP", "BASIC_GROUP", "DISCUSSION_GROUP"].includes(resource.resource_kind) ||
      !["PARTIAL", "UNKNOWN"].includes(summary.coverage_state)) throw new Error("INVALID_SCOPE");

  const ids = new Set<string>();
  const eligible = new Map<string, string>();
  const blocked = new Set<string>();
  let verified = 0, excluded = 0, unverified = 0;
  for (const row of data.candidates) {
    if (row.tenant_id !== tenant || row.community_id !== community || row.resource_id !== id ||
        !row.candidate_id.trim() || ids.has(row.candidate_id) ||
        row.eligible !== (row.verification === "VERIFIED_ELIGIBLE")) throw new Error("INVALID_CANDIDATE");
    ids.add(row.candidate_id);
    if (!row.eligible) blocked.add(row.subject_id);
    switch (row.verification) {
      case "VERIFIED_ELIGIBLE":
        if (!row.subject_id.trim() || row.exempt_reason || row.excluded_reason) throw new Error("INVALID_ELIGIBILITY");
        if (Array.from(row.subject_id).length > 128 || /[<>\x00-\x1f\x7f-\x9f]/.test(row.subject_id)) {
          throw new Error("INVALID_SELECTOR");
        }
        eligible.set(row.subject_id, row.display_label?.trim() || "");
        verified++;
        break;
      case "EXCLUDED_OR_EXEMPT": excluded++; break;
      case "UNVERIFIED_UNKNOWN": unverified++; break;
      default: throw new Error("UNKNOWN_VERIFICATION");
    }
  }
  if (summary.total_candidates !== ids.size || resource.candidate_count !== ids.size ||
      [resource, summary].some(r => r.verified_count !== verified || r.excluded_count !== excluded ||
        r.unverified_count !== unverified)) throw new Error("INCONSISTENT_COVERAGE");
  for (const id of blocked) eligible.delete(id);
  const plans = data.plans;
  const states = ["DRAFT", "RUNNING", "PAUSED", "CANCELLED", "COMPLETED", "EXPIRED"];
  if (new Set(plans.map(p => p.migration_id)).size !== plans.length || plans.some(p =>
    p.tenant_id !== tenant || p.community_id !== community || p.resource_id !== id ||
    !p.migration_id.trim() || p.migration_id.trim() !== p.migration_id ||
    !states.includes(p.state) || !Array.isArray(p.next_actions) ||
    !Number.isSafeInteger(p.version) || p.version < 1 ||
    (p.last_committed_ordinal != null && (!Number.isSafeInteger(p.last_committed_ordinal) ||
      p.last_committed_ordinal < 0 || p.last_committed_ordinal > p.known_count)) ||
    (p.progress_watermark != null && (!Number.isSafeInteger(p.progress_watermark) || p.progress_watermark < 1)) ||
    p.completed_count + p.failed_count + p.pending_count > p.known_count ||
    ![p.known_count, p.completed_count, p.failed_count, p.pending_count].every(n => Number.isSafeInteger(n) && n >= 0)
  )) throw new Error("INVALID_PLAN");
  const active = data.active_plan;
  const plan = plans.find(row => row.migration_id === active?.migration_id);
  const items = data.cohort_items;
  if (active && (!plan || active.resource_id !== id || active.version !== plan.version ||
      active.state !== plan.state || active.progress_watermark !== plan.progress_watermark ||
      active.last_committed_ordinal !== plan.last_committed_ordinal ||
      active.pending_count !== plan.pending_count || active.completed_count !== plan.completed_count ||
      active.failed_count !== plan.failed_count || active.known_count !== plan.known_count)) {
    throw new Error("INCONSISTENT_PLAN");
  }
  if (items.length !== (plan?.known_count ?? 0) ||
      new Set(items.map(item => item.cohort_id)).size !== items.length ||
      items.some((item, index) => item.snapshot_ordinal !== index + 1 || !item.cohort_id.trim() ||
        !item.subject_id.trim() || !["PENDING", "QUEUED", "CONFIRMED", "UNKNOWN", "FAILED",
          "SKIPPED", "CANCELLED"].includes(item.state) || typeof item.external_observation !== "string")) {
    throw new Error("INCONSISTENT_COHORT");
  }
  const checkpoint = data.committed_position;
  if (checkpoint != null && (!plan || checkpoint.migration_id !== plan.migration_id ||
      !Number.isSafeInteger(checkpoint.version) || checkpoint.version < 1 || checkpoint.version > plan.version ||
      !Number.isSafeInteger(checkpoint.ordinal) || checkpoint.ordinal !== plan.last_committed_ordinal ||
      typeof checkpoint.recorded_at !== "string" || !Number.isFinite(Date.parse(checkpoint.recorded_at)))) {
    throw new Error("INCONSISTENT_CHECKPOINT");
  }
  const unresolved = items.filter(item => item.state === "UNKNOWN" ||
    (item.operation_id != null && (!item.operation_state || item.operation_state === "UNKNOWN" ||
      item.external_observation === "UNKNOWN"))).length;
  const reconciled = !!plan && !!checkpoint && checkpoint.ordinal === plan.known_count &&
    plan.known_count > 0 && plan.pending_count === 0 && unresolved === 0 &&
    plan.completed_count === items.filter(item => item.state === "CONFIRMED").length &&
    plan.failed_count === items.filter(item => item.state === "FAILED").length &&
    new Set(items.map(item => item.operation_id)).size === items.length &&
    items.every(item => item.operation_id?.trim() && item.operation_state === item.state &&
      ((item.state === "CONFIRMED" && item.external_observation === "PRESENT") ||
       (item.state === "FAILED" && item.external_observation === "ABSENT")));
  return { ...summary, plans, active, items, checkpoint, unresolved, reconciled, participants: eligible.size, choices: [...eligible],
    manage: data.permitted_actions.includes("migration.manage") };
}

function GroupCoverage({ tenant, subjectId, community, group, ru }: {
  subjectId: string;
  tenant: string; community: string; group: Group; ru: boolean;
}) {
  const [revision, reload] = useState(0);
  const device: MigrationDevice = {
    subjectId,
    confirmEnrollment: () => window.confirm(ru
      ? "Привязать этот браузер к проекту для подтверждения действий? Используйте только своё устройство."
      : "Bind this browser to the project to confirm actions? Only use your own device."),
  };
  const [saving, save] = useState(false);
  const [uncertain, warn] = useState(false);
  const [selectedPlan, selectPlan] = useState<string>();
  const expected = useRef<PlanReceipt | null>(null);
  const pending = useRef<AbortController | null>(null);
  useEffect(() => () => pending.current?.abort(), []);
  function refresh() {
    show(null);
    fail(null);
    reload(n => n + 1);
  }
  const submit: Submit = async operation => {
    if (pending.current || !summary?.manage) return;
    const controller = new AbortController();
    pending.current = controller;
    save(true);
    warn(false);
    try {
      const { result } = await operation(controller.signal);
      if (controller.signal.aborted) return;
      if (!result.migration_id?.trim() || !Number.isSafeInteger(result.version) || result.version < 1)
        throw new Error("INVALID_RECEIPT");
      expected.current = result;
      selectPlan(result.migration_id);
    } catch {
      if (!controller.signal.aborted) warn(true);
    } finally {
      pending.current = null;
      if (!controller.signal.aborted) {
        save(false);
        refresh();
      }
    }
  };
  const [summary, show] = useState<ReturnType<typeof checkedCoverage> | null>(null);
  const [error, fail] = useState<"denied" | "unknown" | "unobserved" | null>(null);
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    void fetchMigrationProjection(tenant, { communityId: community, resourceId: group.id, migrationId: selectedPlan, signal })
      .then(({ result }) => {
        if (signal.aborted) return;
        // A verified binding may exist before the first membership observation.
        const counts = result.coverage_summary;
        if (result.tenant_id === tenant && result.community_id === community &&
            Array.isArray(result.permitted_actions) && result.permitted_actions.includes("migration.read") &&
            result.resources.length === 0 && result.candidates.length === 0 &&
            result.plans.length === 0 && result.active_plan === null && result.cohort_items.length === 0 &&
            counts.total_candidates === 0 && counts.verified_count === 0 &&
            counts.excluded_count === 0 && counts.unverified_count === 0) {
          fail("unobserved");
          return;
        }
        const coverage = checkedCoverage(result, tenant, community, group.id);
        if (selectedPlan && coverage.active?.migration_id !== selectedPlan)
          throw new Error("WRONG_MIGRATION");
        const receipt = expected.current;
        if (receipt) {
          const saved = coverage.plans.find(plan => plan.migration_id === receipt.migration_id);
          warn(!saved || saved.version !== receipt.version || saved.state !== receipt.state ||
            (receipt.last_committed_ordinal != null && receipt.last_committed_ordinal !== saved.last_committed_ordinal) ||
            (receipt.progress_watermark != null && receipt.progress_watermark !== saved.progress_watermark) ||
            (receipt.state !== "COMPLETED" && saved.enforcement_authorized === true) ||
            (receipt.state === "COMPLETED" && !coverage.reconciled));
          expected.current = null;
        }
        show(coverage);
      }).catch(e => {
        if (!signal.aborted) fail(isApiError(e) && (e.httpStatus === 403 || e.code === "FORBIDDEN") ? "denied" : "unknown");
      });
    return () => controller.abort();
  }, [tenant, community, group.id, revision, selectedPlan]);
  return <section className="card-subtle stack-xs" aria-live="polite">
    <button type="button" className="btn" disabled={saving || (!summary && !error)}
      onClick={refresh}>{ru ? "Обновить состояние" : "Refresh status"}</button>
    {uncertain && <p role="alert">{ru ? "Действие не подтверждено. Сверьте состояние перед повтором."
      : "Action unconfirmed. Check status before retrying."}</p>}
    <h3>{group.label} · {ru ? "Доступный охват" : "Available coverage"}</h3>
    {error === "unobserved" ? <p role="status">{ru
      ? "Пока нет данных об участниках этой группы. Когда появятся подтверждённые участники, обновите состояние."
      : "No members have been observed in this group yet. Refresh once membership has been confirmed."}</p>
      : error ? <p role="alert">{error === "denied"
      ? (ru ? "Нет права на чтение охвата." : "Coverage read access denied.")
      : (ru ? "Охват группы не подтверждён. Обновите данные." : "Coverage unavailable. Refresh the data.")}</p>
      : !summary ? <p>{ru ? "Загружаем охват…" : "Loading coverage…"}</p>
      : <div className="stack-xs" data-testid="group-coverage">
        <strong>{ru ? "Подтверждённых участников" : "Verified members"} · {summary.participants}</strong>
        <p>{summary.coverage_state === "UNKNOWN" || !summary.total_candidates
          ? (ru ? "Охват неизвестен" : "Coverage unknown") : (ru ? "Частичный охват" : "Partial coverage")}</p>
        <p>{ru ? "Записей всего" : "Observed records"} · {summary.total_candidates}</p>
        <p>{ru ? "Допущено" : "Eligible"} · {summary.verified_count}</p>
        <p>{ru ? "Исключено" : "Excluded or exempt"} · {summary.excluded_count}</p>
        <p>{ru ? "Не проверено" : "Unverified"} · {summary.unverified_count}</p>
        <small>{ru ? "Учитываются только известные наблюдения. Полная численность группы неизвестна. Просмотр не запускает оформление."
          : "Only observed records are counted. Total group membership is unknown. Viewing coverage does not start onboarding."}</small>
        {saving && <p role="status">{ru ? "Ожидаем ответ…" : "Waiting for confirmation…"}</p>}
        <fieldset disabled={saving} style={{ minWidth: 0, padding: 0, border: 0 }} className="stack-sm">
        {summary.plans.map(plan => <div className="stack-xs" key={plan.migration_id}>
          <PlanStatus {...{ tenant, plan, ru, submit, device }} manage={summary.manage}
            reconciled={summary.active?.migration_id === plan.migration_id && summary.reconciled} />
          {summary.active?.migration_id === plan.migration_id ?
            <>
              <div data-testid="migration-progress" role="status">
                {summary.checkpoint ? <>
                  <p>{ru ? "Сохранено записей" : "Committed records"} · {summary.checkpoint.ordinal} / {plan.known_count}</p>
                  {plan.known_count > 0 && <progress value={summary.checkpoint.ordinal} max={plan.known_count}
                    aria-label={ru ? "Позиция обработки" : "Processing position"} />}
                  <p>{ru ? "Контрольная точка" : "Checkpoint"} · v{summary.checkpoint.version} · {summary.checkpoint.recorded_at}</p>
                </> : <p>{ru ? "Нет подтверждённой контрольной точки." : "No verified checkpoint."}</p>}
                <p>{ru ? "Связанные операции" : "Linked operations"} · {summary.items.filter(item => item.operation_id && item.operation_state).length}</p>
                <p>{ru ? "Требуют сверки" : "Need reconciliation"} · {summary.unresolved}</p>
                {["RUNNING", "PAUSED"].includes(plan.state) &&
                  (!summary.reconciled || !plan.next_actions.includes("FINISH")) &&
                  <small>{ru ? "Завершение недоступно до сверки контрольной точки и всех квитанций."
                    : "Completion requires a verified checkpoint and all operation receipts."}</small>}
              </div>
              <details>
                <summary>{ru ? "Результаты по участникам" : "Member outcomes"}</summary>
                <MigrationCohortList locale={ru ? "ru" : "en"} planState={plan.state} items={summary.items} />
              </details>
            </> :
            <button type="button" className="btn" onClick={() => { selectPlan(plan.migration_id); refresh(); }}>
              {ru ? "Проверить результаты плана" : "Check plan outcomes"}
            </button>}
        </div>)}
        {summary.manage ? <PlanPreview {...{ tenant, group, ru, submit, device }} choices={summary.choices} />
          : <p>{ru ? "Можно только просматривать охват. Для запуска нужен доступ к управлению оформлением."
            : "You can view coverage. Starting a plan requires permission to manage onboarding."}</p>}
        </fieldset>
      </div>}
  </section>;
}

function PlanPreview({ tenant, group, ru, choices, submit, device }: {
  device: MigrationDevice;
  submit: Submit;
  tenant: string; group: Group; ru: boolean; choices: [string, string][];
}) {
  const [subjects, select] = useState<string[]>([]);
  const [notice, setNotice] = useState("");
  const [deadline, setDeadline] = useState("");
  const [preview, show] = useState<MigrationPlanPreviewResult | null>(null);
  const [busy, wait] = useState(false);
  const [error, fail] = useState<"expired" | "denied" | "invalid" | null>(null);
  const request = useRef<AbortController | null>(null);
  useEffect(() => () => request.current?.abort(), []);
  useEffect(() => {
    if (!preview) return;
    const timer = window.setTimeout(() => {
      show(null);
      fail("expired");
    }, Date.parse(preview.valid_until) - Date.now());
    return () => window.clearTimeout(timer);
  }, [preview]);
  function reset() {
    show(null);
    fail(null);
  }
  const start = new Date(notice);
  const end = new Date(deadline);
  const validWindow = start.getTime() > Date.now() && end > start && end.getUTCFullYear() <= 9999;
  const ready = subjects.length > 0 && subjects.length <= 100 && validWindow;
  async function runPreview() {
    if (!ready || request.current) return;
    reset();
    if (start.getTime() <= Date.now()) { fail("invalid"); return; }
    const controller = new AbortController();
    request.current = controller;
    wait(true);
    const { signal } = controller;
    try {
      const { result } = await previewMigrationPlan(tenant, {
        resourceId: group.id, subjectSelectors: subjects,
        noticeAt: start.toISOString().replace(".000Z", "Z"),
        deadlineAt: end.toISOString().replace(".000Z", "Z"), signal,
      });
      if (signal.aborted) return;
      const { eligible_count, excluded_count, unverified_count, coverage_state, valid_until } = result;
      if (result.intent !== "PREVIEW" || result.binding_epoch !== group.epoch ||
          !Number.isSafeInteger(result.entry_policy_revision) || result.entry_policy_revision < 1 ||
          !["PARTIAL", "UNKNOWN"].includes(coverage_state) ||
          ![eligible_count, excluded_count, unverified_count].every(n => Number.isSafeInteger(n) && n >= 0) ||
          eligible_count + excluded_count + unverified_count !== subjects.length ||
          !valid_until.endsWith("Z") || !(Date.parse(valid_until) > Date.now())) {
        throw new Error("INVALID_PREVIEW");
      }
      if (!result.preview_token.trim()) throw new Error("INVALID_PREVIEW");
      show(result);
    } catch (e) {
      if (!signal.aborted) fail(isApiError(e) && e.code === "FORBIDDEN" ? "denied" : "invalid");
    } finally {
      request.current = null;
      if (!signal.aborted) wait(false);
    }
  }

  if (!choices.length) return <p>{ru ? "Нет подтверждённых участников для плана." : "No eligible members for a plan."}</p>;
  return <section className="stack-sm" data-testid="migration-plan">
    <h3>{ru ? "Подготовка плана" : "Prepare a plan"}</h3>
    <fieldset disabled={busy} className="stack-xs" style={{ minWidth: 0 }}>
      <legend>{ru ? "Выбрано участников" : "Selected members"} · {subjects.length}/100</legend>
      {choices.length <= 100 && <button type="button" className="btn" onClick={() => {
        reset(); select(subjects.length === choices.length ? [] : choices.map(([id]) => id));
      }}>{subjects.length === choices.length ? (ru ? "Снять выбор" : "Clear selection")
        : (ru ? "Выбрать всех допущенных" : "Select all eligible")}</button>}
      <div className="stack-xs" style={{ maxHeight: "16rem", overflowY: "auto" }}>
        {choices.map(([id, label], index) => <label key={id} className="touch-target">
          <input type="checkbox" data-testid="plan-member" checked={subjects.includes(id)}
            disabled={subjects.length >= 100 && !subjects.includes(id)}
            onChange={e => {
              reset(); select(e.target.checked ? [...subjects, id] : subjects.filter(value => value !== id));
            }} /> {index + 1} · {label || (ru ? "Участник без имени" : "Unnamed member")}
        </label>)}
      </div>
      <label className="field-group stack-xs">{ru ? "Уведомление (местное время)" : "Notice (local time)"}
        <input type="datetime-local" className="input" data-testid="plan-notice" value={notice}
          onChange={e => { reset(); setNotice(e.target.value); }} />
      </label>
      <label className="field-group stack-xs">{ru ? "Срок оформления (местное время)" : "Deadline (local time)"}
        <input type="datetime-local" className="input" data-testid="plan-deadline" value={deadline}
          onChange={e => { reset(); setDeadline(e.target.value); }} />
      </label>
      {!validWindow && <small>{ru ? "Укажите будущее время уведомления и более поздний срок оформления."
        : "Choose a future notice time and a later deadline."}</small>}
      <button type="button" className="btn" data-testid="plan-preview" disabled={!ready || busy}
        onClick={() => void runPreview()}>{ru ? "Предпросмотр последствий" : "Preview impact"}</button>
    </fieldset>
    <small>{ru ? "Предпросмотр не создаёт план, не отправляет уведомления и не ограничивает участников."
      : "Preview creates no plan, sends no notices and imposes no restrictions."}</small>
    {busy && <p role="status">{ru ? "Проверяем выбор…" : "Checking selection…"}</p>}
    {error && <p role="alert">{error === "expired" ? (ru ? "Срок предпросмотра истёк. Повторите проверку." : "Preview expired. Run it again.")
      : error === "denied" ? (ru ? "Недостаточно прав." : "Access denied.")
      : (ru ? "Предпросмотр не подтверждён. Проверьте сроки и обновите охват." : "Preview unavailable. Check dates and refresh coverage.")}</p>}
    {preview && <div className="card-subtle stack-xs" data-testid="plan-result">
      <strong>{group.label} · {preview.coverage_state === "UNKNOWN"
        ? (ru ? "Охват неизвестен" : "Unknown coverage") : (ru ? "Частичный охват" : "Partial coverage")}</strong>
      <p>{ru ? "Из выбранных могут войти в план" : "Eligible among selected"} · {preview.eligible_count}</p>
      <p>{ru ? "Исключено" : "Excluded"} · {preview.excluded_count}</p>
      <p>{ru ? "Не проверено" : "Unverified"} · {preview.unverified_count}</p>
      <p>{ru ? "Уведомление и срок в UTC" : "Notice and deadline in UTC"} · {start.toISOString()} — {end.toISOString()}</p>
      {preview.eligible_count > 0 && <Confirmation ru={ru} action="COMMIT"
        run={(instructionRu, instructionEn) => submit(async signal => {
          if (Date.parse(preview.valid_until) <= Date.now() || start.getTime() <= Date.now())
            throw new Error("EXPIRED");
          return commitMigrationPlan(tenant, {
            resourceId: group.id, subjectSelectors: subjects,
            noticeAt: start.toISOString().replace(".000Z", "Z"), deadlineAt: end.toISOString().replace(".000Z", "Z"),
            previewToken: preview.preview_token, expectedVersion: preview.entry_policy_revision,
            instructionRu, instructionEn, stepUpProofId: device, signal,
          });
        })} />}
      <p>{ru ? "Результат действителен до" : "Result valid until"} · {preview.valid_until}</p>
    </div>}
  </section>;
}

type PlanReceipt = Pick<MigrationPlanListItem, "migration_id" | "version" | "state"> &
  Partial<Pick<MigrationPlanListItem, "last_committed_ordinal" | "progress_watermark">>;
type Submit = (operation: (signal: AbortSignal) => Promise<{ result: PlanReceipt }>) => Promise<void>;
const labels = {
  COMMIT: ["Создать черновик", "Create draft"],
  ACTIVATE: ["Запустить оформление", "Start onboarding"],
  PAUSE: ["Приостановить", "Pause"],
  RESUME: ["Продолжить", "Resume"],
  FINISH: ["Завершить план", "Finish plan"],
  CANCEL: ["Отменить план", "Cancel plan"],
};

function Confirmation({ ru, action, run }: {
  ru: boolean; action: keyof typeof labels;
  run: (instructionRu: string, instructionEn: string) => Promise<void>;
}) {
  const [russian, setRussian] = useState("");
  const [english, setEnglish] = useState("");
  const [confirmed, confirm] = useState(false);
  const draft = action === "COMMIT";
  const valid = !draft || [russian, english].every(s => s.trim() && !/[<>]/.test(s));
  return <div className="stack-xs">
    {draft && <>
      <label>{ru ? "Инструкция на русском" : "Russian instructions"}
        <textarea className="input" maxLength={2048} value={russian} onChange={e => setRussian(e.target.value)} />
      </label>
      <label>{ru ? "Инструкция на английском" : "English instructions"}
        <textarea className="input" maxLength={2048} value={english} onChange={e => setEnglish(e.target.value)} />
      </label>
    </>}
    {action === "RESUME" && <small>{ru ? "Продолжение сбросит разрешение на ограничения."
      : "Resuming clears enforcement authorization."}</small>}
    {(action === "ACTIVATE" || action === "CANCEL" || action === "FINISH") && <label>
      <input type="checkbox" checked={confirmed} onChange={e => confirm(e.target.checked)} />
      {action === "ACTIVATE" ? (ru ? "Подтверждаю запуск в разрешённой тестовой группе" : "Start in this authorized test group")
        : action === "FINISH" ? (ru ? "Результаты проверены. Завершить план с сохранением ошибок"
          : "Outcomes reviewed. Complete the plan and retain failures")
        : (ru ? "Подтверждаю окончательную отмену" : "Confirm permanent cancellation")}
    </label>}
    <small>{ru ? "Подтвердите действие на привязанном устройстве." : "Confirm on the linked device."}</small>
    <button type="button" className="btn" data-testid={action}
      disabled={!valid || (["ACTIVATE", "CANCEL", "FINISH"].includes(action) && !confirmed)}
      onClick={() => void run(russian, english)}>
      {labels[action][ru ? 0 : 1]}
    </button>
  </div>;
}

const statesRu: Record<string, string> = {
  DRAFT: "Черновик", RUNNING: "В работе", PAUSED: "Приостановлено",
  CANCELLED: "Отменено", COMPLETED: "Завершено", EXPIRED: "Срок истёк",
};

function PlanStatus({ tenant, plan, ru, manage, submit, device, reconciled }: {
  reconciled: boolean;
  tenant: string; plan: MigrationPlanListItem; device: MigrationDevice; ru: boolean; manage: boolean; submit: Submit;
}) {
  const terminal = ["CANCELLED", "COMPLETED", "EXPIRED"].includes(plan.state);
  return <section className="card-subtle stack-xs" data-testid="plan-status">
    <h3>{terminal ? (ru ? "Результат" : "Result") : (ru ? "Состояние" : "Status")} · {ru ? statesRu[plan.state] : plan.state}</h3>
    <p>{ru ? "Уведомление и срок" : "Notice and deadline"} · {plan.notice_at} — {plan.deadline_at}</p>
    <p>{ru ? plan.instruction_ru : plan.instruction_en}</p>
    <p>{plan.migration_id} · v{plan.version} · {plan.phase ?? "—"}</p>
    <p>{ru ? "В плане" : "In plan"} · {plan.known_count}</p>
    <p>{ru ? "Последняя сохранённая позиция" : "Last committed position"} · {plan.last_committed_ordinal ?? "—"}
      {" · "}{ru ? "Метка прогресса" : "Progress watermark"} · {plan.progress_watermark ?? "—"}</p>
    <p>{ru ? "Неизвестная численность" : "Unknown membership"} · {plan.unknown_count ?? (ru ? "нет оценки" : "not estimated")}</p>
    {plan.finish_reason && <p>{ru ? "Причина завершения" : "End reason"} · {plan.finish_reason}</p>}
    <small>{ru ? "Позиция отражает обработку записей. Доставка и результат каждой операции проверяются отдельно."
      : "Position tracks processed records. Check delivery and operation outcomes separately."}</small>
    <p>{ru ? "Завершено по данным плана" : "Completed in plan records"} · {plan.completed_count}</p>
    <p>{ru ? "Ожидают" : "Pending"} · {plan.pending_count}</p>
    <p>{ru ? "Ошибки" : "Failed"} · {plan.failed_count}</p>
    {manage && !terminal && (["ACTIVATE", "PAUSE", "RESUME", "FINISH", "CANCEL"] as const).map(action => {
      const allowed = action === "FINISH" ? reconciled && ["RUNNING", "PAUSED"].includes(plan.state)
        : action === "CANCEL" || plan.state ===
        (action === "ACTIVATE" ? "DRAFT" : action === "PAUSE" ? "RUNNING" : "PAUSED");
      return allowed && plan.next_actions.includes(action) && <Confirmation key={plan.migration_id + ":" + plan.version + ":" + action} {...{ action, ru }}
        run={() => submit(async signal => {
          const receipt = await transitionMigration(tenant, plan, action, device, signal);
          const target = action === "FINISH" ? "COMPLETED" : action === "PAUSE" ? "PAUSED" : action === "CANCEL" ? "CANCELLED" : "RUNNING";
          if (receipt.result.migration_id !== plan.migration_id || receipt.result.state !== target ||
              receipt.result.version !== plan.version + 1) throw new Error("UNVERIFIED_TRANSITION");
          return { result: { ...receipt.result, last_committed_ordinal: plan.last_committed_ordinal,
            progress_watermark: plan.progress_watermark } };
        })} />;
    })}
  </section>;
}
