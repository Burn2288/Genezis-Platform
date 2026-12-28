import "../components/S4R6.css";
import { S4R6Step } from "../components/S4R6Step";
import "../components/s4.css";
import "./PlanStages.css";
import { useEffect, useRef, useState, type ReactNode } from "react";
import type { PersonalProject } from "../api/ftProjects";
import { listBindings, readResources } from "../api/management";
import { commitMigrationPlan, transitionMigration, type MigrationPlanListItem, type MigrationDevice, fetchMigrationProjection, previewMigrationPlan, type MigrationProjectionResult, type MigrationPlanPreviewResult } from "../api/migration";
import type { MigrationCohortDetailItem } from "../api/migration";
import { isApiError } from "../api/client";
import { MigrationNotices } from "../components/MigrationNotices";

type Props = {
  project: PersonalProject;
  subjectId: string;
  locale: "ru" | "en";
  resourceId?: string;
  bindingId?: string;
};

type Group = { id: string; label: string; epoch: number; binding: string };

export function PersonalMigrationView(props: Props) {
  const { project, subjectId, resourceId, locale } = props;
  if (!subjectId.trim() || !project.project_id.trim() || !project.community_id.trim() ||
      project.state !== "ACTIVE" || project.links_stale || (resourceId !== undefined && !resourceId.trim())) {
    return <p role="status">{locale === "ru" ? "Проверьте подключение проекта и группы."
      : "Check the project and group connection."}</p>;
  }
  return <PersonalGroupPicker {...props} tenant={project.project_id} community={project.community_id}
    key={JSON.stringify([subjectId, project.project_id,
    project.community_id, project.version, resourceId, props.bindingId])} />;
}

export function PersonalGroupPicker({ tenant, community, subjectId, resourceId, bindingId, locale, renderRules }:
  Omit<Props, "project"> & { tenant: string; community: string; renderRules?: (id: string) => ReactNode }) {
  const ru = locale === "ru";
  const [groups, setGroups] = useState<Group[] | null>(null);
  const [selected, select] = useState(resourceId ?? "");
  const [failed, fail] = useState(false);
  const [revision, reload] = useState(0);

  useEffect(() => {
    if (!tenant || !community || !subjectId) { fail(true); return; }
    let current = true;
    Promise.all([readResources(tenant), listBindings(tenant)]).then(([resources, bindings]) => {
      if (!current) return;
      const connected = new Map<string, Pick<Group, "epoch" | "binding">>();
      for (const binding of bindings.result.items.filter(b =>
        b.project_id === tenant && b.binding_state === "ACTIVE" && b.binding_id?.trim() &&
        (bindingId === undefined || b.binding_id === bindingId) &&
        b.bot_id?.trim() && b.custody_receipt_id?.trim() &&
        Number.isSafeInteger(b.binding_epoch) && b.binding_epoch > 0 &&
        Number.isSafeInteger(b.credential_epoch) && b.credential_epoch > 0
      )) {
        const id = binding.primary_resource_id;
        if (connected.has(id)) throw new Error("AMBIGUOUS_BINDING");
        connected.set(id, { epoch: binding.binding_epoch, binding: binding.binding_id });
      }
      const available = resources.result.items.filter(r =>
        r.community_id === community && r.resource_type === "GROUP" &&
        (r.state === "VERIFIED" || r.state === "ACTIVE") && r.is_administrator === true &&
        /^-[1-9][0-9]*$/.test(r.provider_chat_id ?? "") && r.resource_id?.trim() &&
        connected.has(r.resource_id) && (!resourceId || r.resource_id === resourceId)
      ).map((r, index) => ({ id: r.resource_id, label: r.name || (ru ? "Группа " : "Group ") + (index + 1), ...connected.get(r.resource_id)! }));
      if (new Set(available.map(g => g.id)).size !== available.length) throw new Error("AMBIGUOUS_GROUP");
      setGroups(available);
      if (!resourceId && available.length === 1) select(available[0].id);
    }).catch(() => { if (current) fail(true); });
    return () => { current = false; };
  }, [tenant, community, subjectId, resourceId, bindingId, revision, ru]);

  const group = groups?.find(g => g.id === selected);
  return <section data-s4r6="" className="card stack-md" style={{ minWidth: 0, overflowWrap: "anywhere" }}>
    <h2>{renderRules ? (ru ? "Правила группы" : "Group rules") :
      (ru ? "Оформление существующих участников" : "Existing member onboarding")}</h2>
    {failed ? <p role="alert">{ru ? "Не удалось проверить группы." : "Could not verify groups."}</p>
      : !groups ? <p role="status">{ru ? "Проверяем группы…" : "Checking groups…"}</p>
      : !groups.length ? <p role="status">{ru ? "Нет доступных подтверждённых групп с активной привязкой."
        : "No verified groups with an active binding available."}</p>
      : !resourceId && <label className="field-group stack-xs">{ru ? "Группа" : "Group"}
        <select className="select" data-testid="migration-group" value={group?.id ?? ""}
          onChange={e => select(e.target.value)} style={{ maxWidth: "100%" }}>
          <option value="">{ru ? "Выберите группу" : "Select a group"}</option>
          {groups.map(g => <option key={g.id} value={g.id}>{g.label}</option>)}
        </select>
      </label>}
    <button className="r4-secondary" type="button" disabled={!failed && !groups}
      onClick={() => { fail(false); setGroups(null); reload(n => n + 1); }}>
      {ru ? "Обновить группы" : "Refresh groups"}
    </button>
    {group && (renderRules ? renderRules(group.id) :
      <GroupCoverage key={group.id} {...{ tenant, subjectId, community, group, ru }} />)}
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
  const operations = new Set<string>();
  const linkedIds = new Set<string>();
  const duplicates = new Set<string>();
  for (const item of items) {
    const id = item.operation_id?.trim();
    if (!id) continue;
    if (operations.has(id)) duplicates.add(id);
    operations.add(id);
    if (item.operation_state) linkedIds.add(id);
  }
  const outcomes = items.map(item => {
    const id = item.operation_id?.trim();
    const verified = id && !duplicates.has(id) && item.operation_state === item.state &&
      ((item.state === "CONFIRMED" && item.external_observation === "PRESENT") ||
       (item.state === "FAILED" && item.external_observation === "ABSENT"));
    const uncertain = (id && duplicates.has(id)) || !verified && (item.state === "CONFIRMED" || item.state === "FAILED" ||
      item.state === "UNKNOWN" || (item.operation_id != null && (!item.operation_state ||
        item.operation_state === "UNKNOWN" || item.external_observation === "UNKNOWN")));
    return { item, state: uncertain ? "UNKNOWN" : item.state };
  });
  const unresolved = outcomes.filter(row => row.state === "UNKNOWN").length;
  const confirmed = outcomes.filter(row => row.state === "CONFIRMED").length;
  const failed = outcomes.filter(row => row.state === "FAILED").length;
  const skipped = items.filter(item => item.state === "SKIPPED").length;
  const reconciled = duplicates.size === 0 && skipped === 0 && !!plan && !!checkpoint && checkpoint.ordinal === plan.known_count &&
    plan.known_count > 0 && plan.pending_count === 0 && unresolved === 0 &&
    new Set(items.map(item => item.subject_id)).size === items.length &&
    plan.completed_count + plan.failed_count === plan.known_count &&
    plan.completed_count === confirmed && plan.failed_count === failed;
  return { ...summary, linked: linkedIds.size, hasDuplicates: duplicates.size > 0, skipped,
    plans, active, outcomes, checkpoint, confirmed, failed, unresolved, reconciled, participants: eligible.size, choices: [...eligible],
    manage: data.permitted_actions.includes("migration.manage") };
}

function NoticeHelp({ ru }: { ru: boolean }) {
  return <p>{ru ? <>С даты уведомления доброволец, уже включённый в работающий план, может сам запросить
    инструкцию командой <code>/migration_notice</code> в личном чате с подключённым ботом группы.
    У владельца есть 5 минут, чтобы обработать запрос в «Команды» → «Обработать одно обновление».
    Не более одного ответа на участника за план. Автоматической рассылки и автоматических мер нет.</>
    : <>From the notice time, volunteers already in the running plan can request instructions by sending <code>/migration_notice</code> privately to the group’s connected bot. The owner must process incoming
    updates under Commands → Process one update within 5 minutes of the request. At most one reply per member
    per plan. No automatic broadcasts or enforcement.</>}</p>;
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
  const [stage, open] = useState<"coverage" | "prepare" | "plans">("coverage");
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
      open("plans");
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
  const [error, fail] = useState<"denied" | "unknown" | { unobserved: true; manage: boolean } | null>(null);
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
          fail({ unobserved: true, manage: result.permitted_actions.includes("migration.manage") });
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
  const empty = error && typeof error === "object" ? error : null;
  const canGuide = tenant.startsWith("ft-project-") && (error ? empty?.manage : summary?.manage);
  return <section data-s4r6="" className="card-subtle stack-xs plan-stage" data-r4-level={stage} aria-live="polite">
    <button type="button" className="r4-secondary" hidden={stage === "prepare" && !!summary} disabled={saving || (!summary && !error)}
      onClick={refresh}>{ru ? "Обновить состояние" : "Refresh status"}</button>
    {uncertain && <p role="alert">{ru ? "Действие не подтверждено. Сверьте состояние перед повтором."
      : "Action unconfirmed. Check status before retrying."}</p>}
    {stage !== "coverage" && <button type="button" className="r4-back plan-parent" data-r4-back disabled={saving}
      onClick={() => open("coverage")}>{ru ? "К охвату группы" : "Back to coverage"}</button>}
    {stage === "coverage" && <h3>{group.label} · {ru ? "Доступный охват" : "Available coverage"}</h3>}
    {stage === "coverage" && canGuide && <details data-testid="migration-join-help">
      <summary>{ru ? "Как добавить участника" : "How to add a member"}</summary>
      <p>{ru ? <>После подтверждения участия в группе человек может добровольно записаться в список.
        Для этого он отправляет <code>/migration_join</code> в личном чате с подключённым ботом группы.
        Чтобы отозвать согласие, он отправляет там же <code>/migration_leave</code>.</>
        : <>Once group membership is confirmed, members can opt in by sending <code>/migration_join</code> in
        a private chat with the group’s connected bot. To withdraw consent, send <code>/migration_leave</code> in the same chat.</>}</p>
      <p>{ru ? "Владелец обрабатывает входящие в разделе «Команды» группы, затем обновляет список кнопкой «Обновить состояние»."
        : "The owner processes incoming updates in the group’s Commands section, then selects “Refresh status” to update the list."}</p>
      <NoticeHelp ru={ru} />
    </details>}
    {empty ? <p role="status">{ru
      ? "Пока нет данных об участниках этой группы. Когда появятся подтверждённые участники, обновите состояние."
      : "No members have been observed in this group yet. Refresh once membership has been confirmed."}</p>
      : error ? <p role="alert">{error === "denied"
      ? (ru
        ? "Доступ к охвату не подтверждён. Убедитесь, что выбрана нужная группа. В разделе «Группа и бот» проверьте актуальность прав бота. Уточните, есть ли у вас право читать охват, затем нажмите «Обновить состояние»."
        : "Coverage access could not be verified. Check the selected group and review the bot’s current permissions in Group and bot. Confirm you have permission to read coverage, then select “Refresh status”.")
      : (ru ? "Охват группы не подтверждён. Обновите данные." : "Coverage unavailable. Refresh the data.")}</p>
      : !summary ? <p>{ru ? "Загружаем охват…" : "Loading coverage…"}</p>
      : <div className="stack-xs" data-testid="group-coverage">
        {stage === "coverage" && <>
        <strong>{ru ? "Подтверждённых участников" : "Verified members"} · {summary.participants}</strong>
        <p>{summary.coverage_state === "UNKNOWN" || !summary.total_candidates
          ? (ru ? "Охват неизвестен" : "Coverage unknown") : (ru ? "Частичный охват" : "Partial coverage")}</p>
        <p>{ru ? "Записей всего" : "Observed records"} · {summary.total_candidates}</p>
        <p>{ru ? "Допущено" : "Eligible"} · {summary.verified_count}</p>
        <p>{ru ? "Исключено" : "Excluded or exempt"} · {summary.excluded_count}</p>
        <p>{ru ? "Не проверено" : "Unverified"} · {summary.unverified_count}</p>
        <small>{ru ? "Учитываются только известные наблюдения. Полная численность группы неизвестна. Просмотр не запускает оформление."
          : "Only observed records are counted. Total group membership is unknown. Viewing coverage does not start onboarding."}</small>
        {summary.plans.length > 0 && <button type="button" className="r4-primary" data-testid="show-plans" onClick={() => open("plans")}>
          {ru ? "Ход и результаты" : "Progress and results"} · {summary.plans.length}</button>}
        {summary.manage && (summary.choices.length ? <button type="button" className={summary.plans.length ? "r4-secondary" : "r4-primary"}
          data-testid="prepare-plan" onClick={() => open("prepare")}>{ru ? "Подготовить план" : "Prepare a plan"}</button>
          : <p>{ru ? "Нет подтверждённых участников для плана." : "No eligible members for a plan."}</p>)}
        </>}
        {saving && <p role="status">{ru ? "Ожидаем ответ…" : "Waiting for confirmation…"}</p>}
        <fieldset disabled={saving} style={{ minWidth: 0, padding: 0, border: 0 }} className="stack-sm">
        {stage === "plans" && !summary.plans.length && <p>{ru ? "Нет доступных планов." : "No plans available."}</p>}
        {stage === "plans" && summary.plans.map(plan => <div className="stack-xs" key={plan.migration_id}>
          <PlanStatus {...{ tenant, plan, ru, submit, device }} manage={summary.manage}
            progress={summary.active?.migration_id === plan.migration_id ? summary : null} />
          {summary.manage && plan.state !== "DRAFT" && tenant.startsWith("ft-project-") &&
            <details data-testid="notice-summary"><summary>{ru ? "Уведомления" : "Notices"}</summary>
              <MigrationNotices
                key={JSON.stringify([tenant, group.id, group.binding, group.epoch, plan.migration_id, plan.version])}
                target={{ project_id: tenant, resource_id: group.id, binding_id: group.binding }}
                ru={ru} migrationId={plan.migration_id} version={plan.version} total={plan.known_count} />
            </details>}
          {summary.active?.migration_id === plan.migration_id ?
            <>
              <details>
                <summary>{ru ? "Результаты по участникам" : "Member outcomes"}</summary>
                {summary.outcomes.length === 0 && <p>{ru ? "Нет записей об участниках." : "No member records."}</p>}
                {summary.outcomes.map(({ item, state }) =>
                  <MemberOutcome key={item.cohort_id} {...{ item, state, ru }} />)}
              </details>
            </> :
            <button type="button" className="r4-secondary" onClick={() => { selectPlan(plan.migration_id); refresh(); }}>
              {ru ? "Проверить результаты плана" : "Check plan outcomes"}
            </button>}
        </div>)}
        {summary.manage ? <div hidden={stage !== "prepare"}>
          <PlanPreview {...{ tenant, group, ru, submit, device }} choices={summary.choices} /></div>
          : <p>{ru ? "Можно только просматривать охват. Для запуска нужен доступ к управлению оформлением."
            : "You can view coverage. Starting a plan requires permission to manage onboarding."}</p>}
        </fieldset>
      </div>}
  </section>;
}

const dayMs = 24 * 60 * 60 * 1000;

function localMinute(date: Date) {
  if (!Number.isFinite(date.getTime()) || date.getFullYear() > 9999 || date.getUTCFullYear() > 9999) return "";
  return new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
}

function firstSelectableMinute(time: number) {
  // datetime-local resolves a repeated hour to its first occurrence.
  // Skip minutes that would round-trip to an earlier instant.
  for (let offset = 0; offset <= dayMs; offset += 60000) {
    const value = localMinute(new Date(time + offset));
    if (!value || Date.parse(value) >= time) return value;
  }
  return "";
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
  const [confirming, review] = useState(false);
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
    review(false);
    fail(null);
  }
  const start = new Date(notice);
  const end = new Date(deadline);
  const futureNotice = start.getTime() > Date.now() && localMinute(start) === notice;
  const graceUntil = start.getTime() + 14 * dayMs;
  const earliest = futureNotice ? firstSelectableMinute(graceUntil + 60000) : "";
  const validWindow = futureNotice && end.getTime() > graceUntil && localMinute(end) === deadline;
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
      if (!signal.aborted) fail(isApiError(e) && (e.httpStatus === 403 || e.code === "FORBIDDEN") ? "denied" : "invalid");
    } finally {
      request.current = null;
      if (!signal.aborted) wait(false);
    }
  }

  if (!choices.length) return <p>{ru ? "Нет подтверждённых участников для плана." : "No eligible members for a plan."}</p>;
  const local = (d: Date) => d.toLocaleString(ru ? "ru-RU" : "en-GB", { dateStyle: "short", timeStyle: "short" });
  return <section data-s4r6="" className="stack-sm" data-testid="migration-plan" data-r4-level={preview ? confirming ? "confirm" : "impact" : "prepare"}>
    {preview && <button type="button" className="r4-back" data-r4-back onClick={() => confirming ? review(false) : reset()}>
      {confirming ? (ru ? "К последствиям" : "Back to impact") : (ru ? "Изменить выбор" : "Edit selection")}</button>}
    <S4R6Step ru={ru} current={!preview ? 1 : confirming ? 3 : 2} total={3}
      label={!preview ? (ru ? "Выбор участников" : "Select members")
        : confirming ? (ru ? "Проверка" : "Review") : (ru ? "Оценка охвата" : "Check coverage")} />
    {!preview && <>
    <h3>{ru ? "Подготовка плана" : "Prepare a plan"}</h3>
    <fieldset disabled={busy} className="stack-xs" style={{ minWidth: 0 }}>
      <legend>{ru ? "Выбрано участников" : "Selected members"} · {subjects.length}/100</legend>
      {choices.length <= 100 && <button type="button" className="r4-secondary" onClick={() => {
        reset(); select(subjects.length === choices.length ? [] : choices.map(([id]) => id));
      }}>{subjects.length === choices.length ? (ru ? "Снять выбор" : "Clear selection")
        : (ru ? "Выбрать всех допущенных" : "Select all eligible")}</button>}
      <div className="s4r6-list s4r6-options" style={{ maxHeight: "16rem", overflowY: "auto" }}>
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
          onChange={e => {
            reset();
            const value = e.target.value;
            setNotice(value);
            const date = new Date(value);
            if (!deadline && date.getTime() > Date.now() && localMinute(date) === value)
              setDeadline(firstSelectableMinute(date.getTime() + 15 * dayMs));
          }} />
      </label>
      <label className="field-group stack-xs">{ru ? "Срок оформления (местное время)" : "Deadline (local time)"}
        <input type="datetime-local" className="input" data-testid="plan-deadline" value={deadline} min={earliest || undefined}
          onChange={e => { reset(); setDeadline(e.target.value); }} />
      </label>
      <small>{ru ? "Выберите будущее время уведомления. До срока оформления должно пройти больше 14 полных суток."
        : "Choose a future notice time. The deadline must be more than 14 full days after notice."}</small>
      {earliest && <small aria-live="polite">
        {ru ? "Самый ранний срок по местному времени" : "Earliest deadline in local time"} · {earliest.replace("T", " ")}
      </small>}
      {((notice && !futureNotice) || (deadline && !validWindow)) &&
        <small role="alert">{ru ? "Проверьте дату и местное время." : "Check the date and local time."}</small>}
      <button type="button" className="r4-primary" data-testid="plan-preview" disabled={!ready || busy}
        onClick={() => void runPreview()}>{ru ? "Предпросмотр последствий" : "Preview impact"}</button>
    </fieldset>
    <small>{ru ? "Предпросмотр не создаёт план, не отправляет уведомления и не ограничивает участников."
      : "Preview creates no plan, sends no notices and imposes no restrictions."}</small>
    </>}
    {busy && <p role="status">{ru ? "Проверяем выбор…" : "Checking selection…"}</p>}
    {error && <p role="alert">{error === "expired" ? (ru ? "Срок предпросмотра истёк. Повторите проверку." : "Preview expired. Run it again.")
      : error === "denied" ? (ru
        ? "Доступ к предпросмотру не подтверждён. Проверьте выбранную группу, права бота в разделе «Группа и бот» и свои права на предпросмотр."
        : "Preview access could not be verified. Check the selected group, the bot’s permissions in Group and bot, and your preview permissions.")
      : (ru ? "Предпросмотр не подтверждён. Проверьте сроки и обновите охват." : "Preview unavailable. Check dates and refresh coverage.")}</p>}
    {preview && <div className="card-subtle stack-xs" data-testid="plan-result">
      <h3>{confirming ? (ru ? "Проверка черновика" : "Review draft") : (ru ? "Последствия" : "Impact")}</h3>
      <strong>{group.label} · {preview.coverage_state === "UNKNOWN"
        ? (ru ? "Охват неизвестен" : "Unknown coverage") : (ru ? "Частичный охват" : "Partial coverage")}</strong>
      <p>{ru ? "Из выбранных могут войти в план" : "Eligible among selected"} · {preview.eligible_count}</p>
      <p>{ru ? "Исключено" : "Excluded"} · {preview.excluded_count}</p>
      <p>{ru ? "Не проверено" : "Unverified"} · {preview.unverified_count}</p>
      <p>{ru ? "Уведомление" : "Notice"} · {local(start)}</p>
      <p>{ru ? "Крайний срок" : "Deadline"} · {local(end)}</p>
      {preview.eligible_count > 0 && !confirming && <button type="button" className="r4-primary" data-testid="review-plan"
        onClick={() => review(true)}>{ru ? "К подтверждению" : "Review draft"}</button>}
      <div hidden={!confirming}>
      <small>{ru ? "Создание черновика не запускает оформление." : "Saving a draft does not start onboarding."}</small>
      {preview.eligible_count > 0 && <Confirmation ru={ru} action="COMMIT"
        run={(instructionRu, instructionEn) => submit(async signal => {
          if (!validWindow || Date.parse(preview.valid_until) <= Date.now() || start.getTime() <= Date.now())
            throw new Error("EXPIRED");
          return commitMigrationPlan(tenant, {
            resourceId: group.id, subjectSelectors: subjects,
            noticeAt: start.toISOString().replace(".000Z", "Z"), deadlineAt: end.toISOString().replace(".000Z", "Z"),
            previewToken: preview.preview_token, expectedVersion: preview.entry_policy_revision,
            instructionRu, instructionEn, stepUpProofId: device, signal,
          });
        })} />}
      </div><p>{ru ? "Результат действителен до" : "Result valid until"} · {local(new Date(preview.valid_until))}</p>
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
    <button type="button" className={action === "CANCEL" ? "r4-danger" : "r4-primary"} data-testid={action}
      disabled={!valid || (["ACTIVATE", "CANCEL", "FINISH"].includes(action) && !confirmed)}
      onClick={() => void run(russian, english)}>
      {labels[action][ru ? 0 : 1]}
    </button>
  </div>;
}

const states: Record<string, [string, string]> = {
  DRAFT: ["Черновик", "Draft"], RUNNING: ["В работе", "Running"], PAUSED: ["Приостановлено", "Paused"],
  CANCELLED: ["Отменено", "Cancelled"], COMPLETED: ["Завершено", "Completed"], EXPIRED: ["Срок истёк", "Expired"],
};
const phases = new Map<string, [string, string]>([
  ["SCHEDULED", ["Запланировано", "Scheduled"]], ["NOTICE", ["Оповещение", "Notification"]],
  ["GRACE", ["Срок для самостоятельного оформления", "Grace period"]],
  ["READY_FOR_REVIEW", ["Проверка результатов", "Review"]],
  ["ENFORCING", ["Применение ограничений", "Enforcement"]],
  ["CLEANUP", ["Завершающая обработка", "Cleanup"]],
]);
const memberStates: Record<string, [string, string]> = {
  PENDING: ["Ожидает обработки", "Pending"], QUEUED: ["В очереди", "Queued"],
  CONFIRMED: ["Операция подтверждена", "Operation confirmed"], FAILED: ["Ошибка операции", "Operation failed"],
  UNKNOWN: ["Результат не подтверждён", "Outcome unverified"], SKIPPED: ["Пропущено", "Skipped"],
  CANCELLED: ["Отменено", "Cancelled"],
};

function MemberOutcome({ item, state, ru }: { item: MigrationCohortDetailItem; state: string; ru: boolean }) {
  return <details style={{ overflowWrap: "anywhere" }} data-testid={`migration-cohort-row-${item.cohort_id}`}>
    <summary>{item.snapshot_ordinal} · <bdi>{item.subject_id}</bdi> · {memberStates[state][ru ? 0 : 1]}</summary>
    <p>{ru ? "Операция" : "Operation"} · {item.operation_id || (ru ? "нет данных" : "not recorded")}</p>
    <p>{ru ? "Внешнее подтверждение" : "External observation"} · {item.external_observation === "PRESENT"
      ? (ru ? "действие зафиксировано" : "observed") : item.external_observation === "ABSENT"
      ? (ru ? "действие не зафиксировано" : "absent") : (ru ? "нет данных" : "unknown")}</p>
    {item.last_error && <p>{ru ? "При обработке возникла ошибка." : "Processing encountered an error."}</p>}
  </details>;
}

function PlanStatus({ tenant, plan, ru, manage, submit, device, progress }: {
  progress: ReturnType<typeof checkedCoverage> | null;
  tenant: string; plan: MigrationPlanListItem; device: MigrationDevice; ru: boolean; manage: boolean; submit: Submit;
}) {
  const terminal = ["CANCELLED", "COMPLETED", "EXPIRED"].includes(plan.state);
  const reconciled = progress?.reconciled === true;
  const finalCounts = plan.state === "COMPLETED" && reconciled;
  const checkpoint = progress?.checkpoint;
  const phase = phases.get(plan.phase ?? "");
  const linked = progress?.linked;
  const date = (value: string) => Number.isFinite(Date.parse(value))
    ? new Date(value).toLocaleString(ru ? "ru-RU" : "en-GB", { dateStyle: "short", timeStyle: "short" }) : "—";
  const title = plan.state === "COMPLETED" && !reconciled
    ? (ru ? "Итог не подтверждён" : "Outcome unverified") : states[plan.state][ru ? 0 : 1];
  return <section data-s4r6="" className="r3-card s4-panel stack-xs" data-testid="plan-status">
    <h3>{terminal ? (ru ? "Результат" : "Result") : (ru ? "Состояние" : "Status")} · {title}</h3>
    {plan.known_count > 0 && plan.completed_count >= 0 && plan.completed_count <= plan.known_count && (
      <label className="stack-xs">
        {ru ? "Подтверждено операций" : "Confirmed operations"} · {plan.completed_count} / {plan.known_count}
        <progress style={{width:"100%",accentColor:"var(--r3-accent)"}} max={plan.known_count} value={plan.completed_count} />
      </label>
    )}
    {finalCounts && <div data-testid="migration-final-summary">
      <p>{ru ? "В плане" : "In plan"} · {plan.known_count}
        {" · "}{ru ? "Подтверждено операций" : "Confirmed operations"} · {plan.completed_count}
        {" · "}{ru ? "Ошибки" : "Failures"} · {plan.failed_count}
        {" · "}{ru ? "Ожидают" : "Pending"} · {plan.pending_count}</p>
      <small>{ru ? "Завершение плана не подтверждает вручение инструкций или применение мер."
        : "Plan completion does not confirm instruction delivery or enforcement."}</small>
    </div>}
    {!terminal && phase && <strong>{phase[ru ? 0 : 1]}</strong>}
    <p>{ru ? "Дата уведомления" : "Notice time"} · {date(plan.notice_at)}
      {Number.isFinite(Date.parse(plan.grace_until)) && <>
        {" · "}{ru ? "Конец льготного периода" : "Grace period ends"} · {date(plan.grace_until)}
      </>}
      {" · "}{ru ? "Крайний срок" : "Deadline"} · {date(plan.deadline_at)}</p>
    {plan.state === "RUNNING" && tenant.startsWith("ft-project-") && <details>
      <summary>{ru ? "Как участники получат инструкцию?" : "How do members receive instructions?"}</summary>
      <NoticeHelp ru={ru} />
    </details>}
    {plan.state === "PAUSED" && <p>{ru ? "Обработка на паузе. Продолжение сохранит текущую позицию."
      : "Processing is paused. Resuming keeps the current position."}</p>}
    {progress && <div data-testid="migration-progress" role="status">
      {plan.state !== "DRAFT" && !reconciled && <p>{linked === 0 && tenant.startsWith("ft-project-") && !terminal
        ? (ru ? "Применение ограничений не подтверждено. Отправка инструкций учитывается отдельно."
          : "Restrictions are unverified. Instruction messages are tracked separately.")
        : (ru ? "Результат не подтверждён для всего плана. Проверьте операции по участникам."
          : "The overall outcome is unverified. Check individual member operations.")}</p>}
      {checkpoint ? <>
        <p>{ru ? "Обработано записей" : "Records processed"} · {checkpoint.ordinal} / {plan.known_count}</p>
        {plan.known_count > 0 && <progress value={checkpoint.ordinal} max={plan.known_count}
          aria-label={ru ? "Позиция обработки" : "Processing position"} />}
        <small>{ru ? "Позиция сохранена" : "Position saved"} · {date(checkpoint.recorded_at)}.
          {" "}{ru ? "Обработка записи не подтверждает доставку." : "Processing does not prove delivery."}</small>
      </> : <p>{ru ? "Нет подтверждённой позиции обработки." : "No verified processing position."}</p>}
      <p>{ru ? "Связанные операции" : "Linked operations"} · {linked}</p>
      {progress.hasDuplicates && <p role="alert">{ru
        ? "Идентификаторы операций повторяются. Завершение недоступно."
        : "Duplicate operation IDs. Finishing is unavailable."}</p>}
      {progress.skipped > 0 && <p>{ru ? "Пропущено" : "Skipped"} · {progress.skipped}</p>}
      {!finalCounts && <p>{ru ? "Подтверждено операций" : "Confirmed operations"} · {progress.confirmed}
        {" · "}{ru ? "Ошибки" : "Failures"} · {progress.failed}</p>}
      {progress.unresolved > 0 && <p>{ru ? "Требуют сверки" : "Need reconciliation"} · {progress.unresolved}</p>}
      {["RUNNING", "PAUSED"].includes(plan.state) && !reconciled &&
        <small>{ru ? "Для завершения нужны сохранённая позиция в конце списка и подтверждение каждой операции."
          : "Finishing requires a saved position at the end of the list and a receipt for every operation."}</small>}
    </div>}
    {!finalCounts && <p>{ru ? "В плане" : "In plan"} · {plan.known_count}</p>}
    {!finalCounts && <p>{ru ? "Ожидают" : "Pending"} · {plan.pending_count}</p>}
    {progress && reconciled && ["RUNNING", "PAUSED"].includes(plan.state) && !plan.next_actions.includes("FINISH") &&
      <small>{ru ? "Сервер пока не разрешил завершение. Обновите состояние." : "Finishing is not yet available. Refresh the status."}</small>}
    {plan.finish_reason === "OPERATOR_ABORT" && <p>{ru ? "План отменён оператором." : "Cancelled by the operator."}</p>}
    <details style={{ overflowWrap: "anywhere" }}>
      <summary>{ru ? "Инструкция и сведения о плане" : "Instructions and plan details"}</summary>
      <p>{ru ? plan.instruction_ru : plan.instruction_en}</p>
      {!finalCounts && <p>{ru ? "Счётчики плана до сверки" : "Plan counts before verification"} · {ru ? "обработано" : "processed"} {plan.completed_count}
        {" · "}{ru ? "ошибки" : "failures"} {plan.failed_count}</p>}
      <p>{plan.migration_id} · {ru ? "Версия" : "Version"} {plan.version}</p>
      <p>{ru ? "Последняя позиция в плане" : "Last plan position"} · {plan.last_committed_ordinal ?? "—"}
        {" · "}{ru ? "Версия прогресса" : "Progress revision"} · {plan.progress_watermark ?? "—"}</p>
      <p>{ru ? "Неизвестная численность" : "Unknown membership"} · {plan.unknown_count ?? (ru ? "нет оценки" : "not estimated")}</p>
    </details>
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
