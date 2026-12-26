import { callContract, isApiError, newIdempotencyKey, newRequestId } from "./client";

export const offer = "CR-12.owner.transfer.v1";
export const accept = "CR-12.owner.transfer.accept.v1";

export type OwnerGrant = Readonly<{
  tenant: string;
  projectName?: string;
  ownerName?: string;
  recipientName?: string;
  actor: string;
  owner: string;
  recipient: string;
  version: number;
  expiresAtMs: number;
  permitted: boolean;
} & ({ command: typeof offer; selector: string } |
     { command: typeof accept; transferId: string })>;

const id = (s: string) => typeof s === "string" && !!s.trim() && s.length <= 128;
const positive = (n: number) => Number.isSafeInteger(n) && n > 0;

export function eligible(g: OwnerGrant) {
  return g.permitted === true && [g.tenant, g.owner, g.recipient].every(id) &&
    g.owner !== g.recipient && positive(g.version) && positive(g.expiresAtMs) &&
    g.expiresAtMs <= 8640000000000000 && Date.now() < g.expiresAtMs &&
    (g.command === offer ? g.actor === g.owner && g.selector === g.recipient :
      g.command === accept && g.actor === g.recipient && id(g.transferId));
}

export type AuthorizeOwner = (grant: OwnerGrant, key: string, signal: AbortSignal) =>
  Promise<{ command: OwnerGrant["command"]; actor: string; key: string;
    proof: string; approval?: string; expiresAtMs: number } | null>;

type Result = { transfer_id: string; state: "PENDING_ACCEPTANCE" | "COMPLETED";
  version: number; ownership_epoch?: number };

export async function submitOwner(g: OwnerGrant, authorize: AuthorizeOwner, signal: AbortSignal) {
  if (!eligible(g) || signal.aborted) return "denied";
  const key = newIdempotencyKey();
  const auth = await authorize(g, key, signal).catch(() => null);
  if (!auth) return null;
  if (signal.aborted || !eligible(g) || auth.command !== g.command || auth.actor !== g.actor ||
      auth.key !== key || !id(auth.proof) || (g.command === offer && !id(auth.approval ?? "")) ||
      !positive(auth.expiresAtMs) || auth.expiresAtMs <= Date.now()) return "denied";

  const request_id = newRequestId();
  const reply = await callContract<Result>(g.command, {
    request_id, idempotency_key: key, expected_version: g.version, scope: { kind: "TENANT", tenant_id: g.tenant },
    input: g.command === offer
      ? { recipient_selector: g.selector, approval_id: auth.approval, proof_id: auth.proof }
      : { transfer_id: g.transferId, proof_id: auth.proof },
    security_references: g.command === offer
      ? { proof_id: auth.proof, approval_ids: [auth.approval] }
      : { proof_id: auth.proof },
  }, { mutation: true, signal }).catch((error: unknown) => {
    if (isApiError(error) && !error.unknown && error.httpStatus &&
        error.httpStatus >= 400 && error.httpStatus < 500 && error.httpStatus !== 408) return null;
    throw error;
  });
  if (!reply) return "denied";
  const r = reply.result;
  if (reply.request_id !== request_id || !id(r.transfer_id) || !positive(r.version) ||
      (g.command === offer ? r.state !== "PENDING_ACCEPTANCE" :
        r.state !== "COMPLETED" || r.transfer_id !== g.transferId ||
        r.version <= g.version || !positive(r.ownership_epoch ?? 0))) throw Error();
  return r.state;
}
