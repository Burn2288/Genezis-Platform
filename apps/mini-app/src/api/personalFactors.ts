import { ftRequest } from "./ftRequest";

export type ActiveFactor = { factor_id: string; version: 1 };

// This owner-scoped read is a selector only. The current CR-14 actor, intent
// and credential must still be verified by the server at proof issuance.
export async function activeFactors(project_id: string, signal: AbortSignal): Promise<ActiveFactor[]> {
  if (signal.aborted || !project_id.trim()) throw Error();
  const r = await ftRequest<{ project_id: string; factors: ActiveFactor[] }>("commands",
    { op: "factor_list", project_id }, signal);
  if (signal.aborted || r.project_id !== project_id || !Array.isArray(r.factors) ||
      !r.factors.every(f => typeof f?.factor_id === "string" && /^[a-zA-Z0-9_.:-]{1,128}$/.test(f.factor_id)
        && f.version === 1) || new Set(r.factors.map(f => f.factor_id)).size !== r.factors.length) throw Error();
  return r.factors;
}
