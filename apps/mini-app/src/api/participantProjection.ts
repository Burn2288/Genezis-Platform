import type { AccessProjectionResult, AccessRequestProjectionItem, AccessRequestState, TelegramObservationState } from "./accessQueue";

type RequestEntry = {
  request: AccessRequestState;
  kind: "JOIN" | "ADDITIONAL";
  created: number;
  resource: number | null;
  source: "AUTO_ENQUEUE" | "MANUAL_REQUEST" | "UNKNOWN";
};

export type Participant = {
  subjectId: string;
  resourceIds: Map<number, string>;
  number: number;
  telegramNumber?: string;
  onboarding: "SUBMITTED" | "IN_PROGRESS" | "EXPIRED" | "UNKNOWN";
  history: RequestEntry[];
  access: Map<number, TelegramObservationState>;
};

// Retain selectors in memory for scoped reads only. Queue rows may contain answers, reviewer notes and internal IDs.
export function projectParticipants(data: AccessProjectionResult, tenant: string, community: string) {
  if (!tenant || !community || data.tenant_id !== tenant || data.view !== "QUEUE" ||
      data.resource_id !== null || data.state_filter !== "ALL" || !Array.isArray(data.items)) {
    throw Error("Invalid participant scope");
  }
  // Projection has no resource names. Numbers only link requests within this snapshot.
  const resources = new Map<string, number>();
  const people = new Map<string, Participant>();
  // The queue is ordered by last update. A late decision on an older request
  // should not replace a more recently submitted request.
  const rows: AccessRequestProjectionItem[] = [...data.items].sort((a, b) => Date.parse(b.created_at) - Date.parse(a.created_at));
  for (const row of rows) {
    if (row.tenant_id !== tenant) throw Error("Invalid request scope");
    if (row.community_id !== community) continue;
    const created = Date.parse(row.created_at);
    if (!row.subject_id?.trim() || !Number.isFinite(created) ||
        !["JOIN", "ADDITIONAL"].includes(row.kind) ||
        !["PENDING", "APPROVED", "DECLINED", "CANCELLED", "EXPIRED"].includes(row.state)) {
      throw Error("Invalid participant record");
    }
    let person = people.get(row.subject_id);
    if (!person) {
      const status = row.onboarding_state;
      person = {
        subjectId: row.subject_id, resourceIds: new Map(),
        number: people.size + 1,
        telegramNumber: /^subj-tg-([1-9]\d{0,18})$/.exec(row.subject_id)?.[1],
        onboarding: status === "SUBMITTED" || status === "IN_PROGRESS" || status === "EXPIRED"
          ? status : "UNKNOWN",
        history: [],
        access: new Map(),
      };
      people.set(row.subject_id, person);
    }
    let resource = null;
    if (row.resource_id?.trim()) {
      resource = resources.get(row.resource_id) ?? resources.size + 1;
      resources.set(row.resource_id, resource);
      person.resourceIds.set(resource, row.resource_id);
      // CR-06 observes the latest episode per subject/resource, not the outcome
      // of each historical request. Neither approval nor operation state proves presence.
      const observed = row.telegram_observation;
      const prior = person.access.get(resource);
      person.access.set(resource, (!prior || prior === observed) &&
        (observed === "PRESENT" || observed === "ABSENT") ? observed : "UNKNOWN");
    }
    const action = row.history?.find(event => event.from_state === null)?.action;
    person.history.push({
      request: row.state, kind: row.kind, created, resource,
      source: action === "AUTO_ENQUEUE" || action === "MANUAL_REQUEST" ? action : "UNKNOWN",
    });
  }
  return Array.from(people.values());
}
