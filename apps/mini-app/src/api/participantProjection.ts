import type { AccessProjectionResult, AccessRequestState } from "./accessQueue";

export type Participant = {
  number: number;
  telegramNumber?: string;
  onboarding: "SUBMITTED" | "IN_PROGRESS" | "EXPIRED" | "UNKNOWN";
  request: AccessRequestState;
  kind: "JOIN" | "ADDITIONAL";
  created: number;
  count: number;
};

// Only retain display data. Queue rows may contain answers, reviewer notes and internal IDs.
export function projectParticipants(data: AccessProjectionResult, tenant: string, community: string) {
  if (!tenant || !community || data.tenant_id !== tenant || data.view !== "QUEUE" ||
      data.resource_id !== null || data.state_filter !== "ALL" || !Array.isArray(data.items)) {
    throw Error("Invalid participant scope");
  }
  const people = new Map<string, Participant>();
  // The queue is ordered by last update. A late decision on an older request
  // should not replace a more recently submitted request.
  const rows = [...data.items].sort((a, b) => Date.parse(b.created_at) - Date.parse(a.created_at));
  for (const row of rows) {
    if (row.tenant_id !== tenant) throw Error("Invalid request scope");
    if (row.community_id !== community) continue;
    const created = Date.parse(row.created_at);
    if (!row.subject_id?.trim() || !Number.isFinite(created) ||
        !["JOIN", "ADDITIONAL"].includes(row.kind) ||
        !["PENDING", "APPROVED", "DECLINED", "CANCELLED", "EXPIRED"].includes(row.state)) {
      throw Error("Invalid participant record");
    }
    const person = people.get(row.subject_id);
    if (person) {
      person.count++;
      continue;
    }
    const status = row.onboarding_state;
    people.set(row.subject_id, {
      number: people.size + 1,
      telegramNumber: /^subj-tg-([1-9]\d{0,18})$/.exec(row.subject_id)?.[1],
      onboarding: status === "SUBMITTED" || status === "IN_PROGRESS" || status === "EXPIRED"
        ? status : "UNKNOWN",
      request: row.state, kind: row.kind, created, count: 1,
    });
  }
  return Array.from(people.values());
}
