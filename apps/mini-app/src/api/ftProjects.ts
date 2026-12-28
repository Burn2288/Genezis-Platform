import { ftRequest } from "./ftRequest";
export const steps = {
  project: "Проект",
  resource: "Ресурс",
  bot: "Бот",
  commands: "Команды",
};
export type Step = keyof typeof steps;
const eventKinds = ["created", "edited", "activated", "registered", "verified",
  "unconfirmed", "staged", "connected", "disconnected"] as const;
export type ProjectEventKind = typeof eventKinds[number];
export type PersonalProject = {
  recent_events?: { at: number; kind: ProjectEventKind }[];
  resource_count?: number;
  pending_connection_count?: number;
  primary_connection_pending?: boolean;
  problem_resources?: { name: string; reason: "rights" | "unconfirmed"; group: boolean }[];
  project_id: string;
  community_id: string;
  name: string;
  description?: string;
  can_delete_draft?: boolean;
  state: "STAGED" | "ACTIVE" | "DISABLED";
  version: number;
  step: Step;
  resource_id: string | null;
  binding_id: string | null;
  links_stale: boolean;
  project_session_linked?: boolean;
  connection_assurance_unavailable?: boolean;
  connection_assurance?: "DEVICE_ED25519_V1";
  authority_version?: number;
};
export type Workspace = {
  quota?: import("../components/FtProjectQuota").FtProjectQuotaSnapshot;
  projects: PersonalProject[];
  version: number;
  selected_project_id: string | null;
  created_project_id?: string;
  project_id?: string;
  activation_operation_id?: string;
};
export type Command =
  | { op: "list" }
  | {
      op: "create";
      name: string;
      description?: string;
  can_delete_draft?: boolean;
      expected_version: number;
      idempotency_key: string;
    }
  | {
      op: "edit";
      project_id: string;
      expected_version: number;
      name: string;
      description: string;
    }
  | { op: "switch" | "activate" | "delete_draft"; project_id: string; expected_version: number }
  | {
      op: "save";
      project_id: string;
      expected_version: number;
      step: Step;
      resource_id: string | null;
      binding_id: string | null;
    };
const id = (x: unknown) => typeof x === "string" && x.trim().length > 0;
const version = (x: number) => Number.isSafeInteger(x) && x >= 0;
function project(p: PersonalProject) {
  return (
    p &&
    id(p.project_id) &&
    id(p.community_id) &&
    id(p.name) &&
    (p.recent_events === undefined || (Array.isArray(p.recent_events) &&
      p.recent_events.length <= 5 && p.recent_events.every(e => e && eventKinds.includes(e.kind) &&
        version(e.at) && e.at > 0 && e.at <= 8640000000000))) &&
    (p.resource_count === undefined || version(p.resource_count)) &&
    (p.pending_connection_count === undefined
      ? p.primary_connection_pending === undefined
      : p.state === "ACTIVE" && version(p.pending_connection_count) &&
        typeof p.primary_connection_pending === "boolean" &&
        (!p.primary_connection_pending || p.pending_connection_count > 0) &&
        (p.resource_count === undefined || p.pending_connection_count <= p.resource_count)) &&
    (p.problem_resources === undefined || (Array.isArray(p.problem_resources) &&
      p.problem_resources.every(r => r && id(r.name) && typeof r.group === "boolean" &&
        (r.reason === "rights" || r.reason === "unconfirmed")))) &&
    (p.description === undefined ||
      (typeof p.description === "string" && Array.from(p.description).length <= 2048)) &&
    version(p.version) &&
    ["STAGED", "ACTIVE", "DISABLED"].includes(p.state) &&
    Object.hasOwn(steps, p.step) &&
    typeof p.links_stale === "boolean" &&
    (p.project_session_linked === undefined || typeof p.project_session_linked === "boolean") &&
    (p.connection_assurance === undefined ||
      (p.connection_assurance === "DEVICE_ED25519_V1" &&
        p.state === "ACTIVE" &&
        typeof p.authority_version === "number" &&
        version(p.authority_version) &&
        p.authority_version > 0)) &&
    (p.connection_assurance_unavailable === undefined ||
      typeof p.connection_assurance_unavailable === "boolean") &&
    (p.resource_id === null || id(p.resource_id)) &&
    (p.binding_id === null || (id(p.binding_id) && id(p.resource_id)))
  );
}
// This endpoint accepts a strict Command without the normal request envelope.
export async function personalProjects(
  command: Command,
  signal?: AbortSignal,
): Promise<Workspace> {
  const w = await ftRequest<Workspace>("projects", command, signal);
  if (
    !w ||
    !version(w.version) ||
    !Array.isArray(w.projects) ||
    !w.projects.every(project) ||
    new Set(w.projects.map((p) => p.project_id)).size !== w.projects.length
  )
    throw Error();
  const current = w.projects.find(
    (p) => p.project_id === w.selected_project_id,
  );
  if (
    (w.selected_project_id !== null && (!current || current.links_stale)) ||
    (command.op === "create" &&
      (!id(w.created_project_id) ||
        !w.projects.some((p) => p.project_id === w.created_project_id))) ||
    (command.op === "delete_draft" &&
      (w.version !== command.expected_version + 1 || w.selected_project_id !== null ||
        w.projects.some(p => p.project_id === command.project_id))) ||
    (command.op === "edit" &&
      (current?.project_id !== command.project_id ||
        current.name !== command.name ||
        current.description !== command.description ||
        w.version !== command.expected_version + 1)) ||
    (command.op === "activate" &&
      (current?.project_id !== command.project_id ||
        current.state !== "ACTIVE" ||
        (w.project_id !== undefined && w.project_id !== command.project_id) ||
        (w.activation_operation_id !== undefined &&
          !id(w.activation_operation_id)) ||
        w.version < command.expected_version)) ||
    ((command.op === "switch" || command.op === "save") &&
      current?.project_id !== command.project_id) ||
    (command.op === "save" && current?.step !== command.step)
  )
    throw Error();
  return w;
}
