import { useEffect, useState } from "react";
import type { PersonalProject } from "../api/ftProjects";
import { listBindings, readResources } from "../api/management";
import { fetchMigrationProjection, type MigrationProjectionResult } from "../api/migration";
import { isApiError } from "../api/client";

type Props = {
  project: PersonalProject;
  subjectId: string;
  locale: "ru" | "en";
  resourceId?: string;
};

type Group = { id: string; label: string };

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

function MigrationGroups({ project, resourceId, locale }: Props) {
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
      const connected = new Set(bindings.result.items.filter(b =>
        b.project_id === tenant && b.binding_state === "ACTIVE" && b.binding_id?.trim() &&
        b.bot_id?.trim() && b.custody_receipt_id?.trim() &&
        Number.isSafeInteger(b.binding_epoch) && b.binding_epoch > 0 &&
        Number.isSafeInteger(b.credential_epoch) && b.credential_epoch > 0
      ).map(b => b.primary_resource_id));
      const available = resources.result.items.filter(r =>
        r.community_id === community && r.resource_type === "GROUP" &&
        (r.state === "VERIFIED" || r.state === "ACTIVE") && r.is_administrator === true &&
        /^-[1-9][0-9]*$/.test(r.provider_chat_id ?? "") && r.resource_id?.trim() &&
        connected.has(r.resource_id) && (!resourceId || r.resource_id === resourceId)
      ).map(r => ({ id: r.resource_id, label: r.name || r.resource_id }));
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
    {group && <GroupCoverage key={group.id} {...{ tenant, community, group, ru }} />}
  </section>;
}

// Only report observations belonging to the selected group. A missing resource
// or inconsistent snapshot cannot establish even a zero count.
function checkedCoverage(data: MigrationProjectionResult, tenant: string, community: string, id: string) {
  const resource = data.resources[0];
  const summary = data.coverage_summary;
  if (data.tenant_id !== tenant || data.community_id !== community ||
      !Array.isArray(data.permitted_actions) || !data.permitted_actions.includes("migration.read") ||
      data.resources.length !== 1 || resource.resource_id !== id || resource.tenant_id !== tenant ||
      resource.community_id !== community || !["SUPERGROUP", "BASIC_GROUP", "DISCUSSION_GROUP"].includes(resource.resource_kind) ||
      !["PARTIAL", "UNKNOWN"].includes(summary.coverage_state)) throw new Error("INVALID_SCOPE");

  const ids = new Set<string>();
  const eligible = new Set<string>();
  let verified = 0, excluded = 0, unverified = 0;
  for (const row of data.candidates) {
    if (row.tenant_id !== tenant || row.community_id !== community || row.resource_id !== id ||
        !row.candidate_id.trim() || ids.has(row.candidate_id) ||
        row.eligible !== (row.verification === "VERIFIED_ELIGIBLE")) throw new Error("INVALID_CANDIDATE");
    ids.add(row.candidate_id);
    switch (row.verification) {
      case "VERIFIED_ELIGIBLE":
        if (!row.subject_id.trim() || row.exempt_reason || row.excluded_reason) throw new Error("INVALID_ELIGIBILITY");
        eligible.add(row.subject_id);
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
  return { ...summary, participants: eligible.size };
}

function GroupCoverage({ tenant, community, group, ru }: {
  tenant: string; community: string; group: Group; ru: boolean;
}) {
  const [summary, show] = useState<ReturnType<typeof checkedCoverage> | null>(null);
  const [error, fail] = useState<"denied" | "unknown" | null>(null);
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    void fetchMigrationProjection(tenant, { communityId: community, resourceId: group.id, signal })
      .then(({ result }) => {
        if (!signal.aborted) show(checkedCoverage(result, tenant, community, group.id));
      }).catch(e => {
        if (!signal.aborted) fail(isApiError(e) && e.code === "FORBIDDEN" ? "denied" : "unknown");
      });
    return () => controller.abort();
  }, [tenant, community, group.id]);
  return <section className="card-subtle stack-xs" aria-live="polite">
    <h3>{group.label} · {ru ? "Доступный охват" : "Available coverage"}</h3>
    {error ? <p role="alert">{error === "denied"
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
      </div>}
  </section>;
}
