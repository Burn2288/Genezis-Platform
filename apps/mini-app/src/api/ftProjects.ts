import { sessionFetch, missingSession } from "../api/sessionBoundary";
import { getCsrfToken } from "./client";

export const steps = {
  project: "Проект",
  resource: "Ресурс",
  bot: "Бот",
  commands: "Команды",
};
export type Step = keyof typeof steps;
export type PersonalProject = {
  project_id: string;
  community_id: string;
  name: string;
  state: "STAGED" | "ACTIVE" | "DISABLED";
  version: number;
  step: Step;
  resource_id: string | null;
  binding_id: string | null;
  links_stale: boolean;
};
export type Workspace = {
  projects: PersonalProject[];
  version: number;
  selected_project_id: string | null;
  created_project_id?: string;
};
export type Command =
  | { op: "list" }
  | {
      op: "create";
      name: string;
      expected_version: number;
      idempotency_key: string;
    }
  | { op: "switch"; project_id: string; expected_version: number }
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
    version(p.version) &&
    ["STAGED", "ACTIVE", "DISABLED"].includes(p.state) &&
    Object.hasOwn(steps, p.step) &&
    typeof p.links_stale === "boolean" &&
    (p.resource_id === null || id(p.resource_id)) &&
    (p.binding_id === null || (id(p.binding_id) && id(p.resource_id)))
  );
}
// This endpoint accepts a strict Command without the normal request envelope.
export async function personalProjects(
  command: Command,
  signal?: AbortSignal,
): Promise<Workspace> {
  const token = getCsrfToken();
  if (!token) {
    missingSession();
    throw new Error("401");
  }
  const controller = new AbortController();
  const abort = () => controller.abort();
  signal?.addEventListener("abort", abort, { once: true });
  const timer = setTimeout(abort, 15000);
  try {
    const response = await sessionFetch("/v2/contracts/FT.projects.v1", {
      method: "POST",
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      signal: controller.signal,
      headers: {
        "Content-Type": "application/json",
        "X-Contract-Version": "1",
        "X-Contract-Manifest": "2",
        "X-CSRF-Token": token,
      },
      body: JSON.stringify(command),
    });
    if (!response.ok) throw new Error(String(response.status));
    const {
      result: w,
      correlation_id,
    }: { result: Workspace; correlation_id: string } = await response.json();
    if (
      !id(correlation_id) ||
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
      ((command.op === "switch" || command.op === "save") &&
        current?.project_id !== command.project_id) ||
      (command.op === "save" && current?.step !== command.step)
    )
      throw Error();
    return w;
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", abort);
  }
}
