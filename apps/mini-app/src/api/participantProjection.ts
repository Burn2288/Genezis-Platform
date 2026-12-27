import type { AccessProjectionResult, AccessRequestProjectionItem, AccessRequestState, TelegramObservationState } from "./accessQueue";

type RequestEntry = {
  request: AccessRequestState;
  kind: "JOIN" | "ADDITIONAL";
  created: number;
  resource: number | null;
  source: "AUTO_ENQUEUE" | "MANUAL_REQUEST" | "UNKNOWN";
};

type GroupCheck = { status: "PRESENT" | "ABSENT"; checked_at: number } | null;

export type Participant = {
  membership?: { submission: string; version: number; resource: number; checked: GroupCheck };
  subjectId: string;
  resourceIds: Map<number, string>;
  number: number;
  displayName?: string;
  telegramNumber?: string;
  onboarding: "SUBMITTED" | "IN_PROGRESS" | "EXPIRED" | "UNKNOWN";
  history: RequestEntry[];
  access: Map<number, TelegramObservationState>;
};

// Retain selectors in memory for scoped reads only. Queue rows may contain answers, reviewer notes and internal IDs.
export type DirectorySnapshot = {
  membership_checks?: { request_id: string; version: number; checked: GroupCheck }[];
  tenant_id: string;
  community_id: string;
  observations: {subject_id: string; resource_id: string; presence: TelegramObservationState}[];
};

export function projectParticipants(data: AccessProjectionResult, tenant: string, community: string, snapshot?: DirectorySnapshot) {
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
      const label = row.applicant_label?.trim();
      person = {
        displayName: label && label !== row.subject_id && !label.includes(row.subject_id) &&
          !/^(Applicant\s*\(|subj-|ID\s|Telegram\s*№)/i.test(label) ? label : undefined,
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
  if (snapshot !== undefined) {
    if (snapshot.tenant_id !== tenant || snapshot.community_id !== community ||
        !Array.isArray(snapshot.observations)) throw Error("Invalid directory scope");
    const seen = new Set<string>();
    for (const {subject_id, resource_id, presence} of snapshot.observations) {
      const key = JSON.stringify([subject_id, resource_id]);
      const id = /^subj-tg-([1-9]\d{0,18})$/.exec(subject_id)?.[1];
      if (!id || !resource_id?.trim() || seen.has(key) ||
          !["PRESENT", "ABSENT", "UNKNOWN"].includes(presence)) throw Error("Invalid observation");
      seen.add(key);
      let person = people.get(subject_id);
      if (!person) {
        person = {subjectId: subject_id, telegramNumber: id, number: people.size + 1,
          resourceIds: new Map(), onboarding: "UNKNOWN", history: [], access: new Map()};
        people.set(subject_id, person);
      }
      const number = resources.get(resource_id) ?? resources.size + 1;
      resources.set(resource_id, number);
      // Only queue-backed resources may trigger additional detail reads.
      person.access.set(number, presence);
    }
    if (snapshot.membership_checks !== undefined) {
      if (!Array.isArray(snapshot.membership_checks)) throw Error("Invalid membership checks");
      const checks = new Map<string, typeof snapshot.membership_checks[number]>();
      for (const check of snapshot.membership_checks) {
        const { request_id, version, checked } = check;
        if (!request_id?.trim() || checks.has(request_id) || !Number.isSafeInteger(version) || version < 1 ||
            (checked !== null && (!(checked?.status === "PRESENT" || checked?.status === "ABSENT") ||
              !Number.isSafeInteger(checked.checked_at) || checked.checked_at <= 0))) {
          throw Error("Invalid membership check");
        }
        checks.set(request_id, check);
      }
      const joined = new Set<string>();
      for (const row of rows) {
        if (row.community_id !== community || row.kind !== "JOIN" || joined.has(row.subject_id)) continue;
        // Never fall back to an older approval when the newest JOIN is ineligible.
        joined.add(row.subject_id);
        const check = checks.get(row.request_id);
        const resource = resources.get(row.resource_id);
        const person = people.get(row.subject_id);
        if (!check || check.version !== row.version || row.state !== "APPROVED" ||
            !row.submission_id?.trim() || !resource || !person?.resourceIds.has(resource)) continue;
        const { checked } = check;
        person.membership = {
          submission: row.submission_id, version: row.version, resource,
          checked: checked && { status: checked.status, checked_at: checked.checked_at },
        };
      }
    }
  }
  return Array.from(people.values());
}
