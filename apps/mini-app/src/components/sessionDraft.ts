import { useState } from "react";
import { useSession } from "../state/sessionContext";

// In-memory allowlist. Never store credentials, Telegram data or request bodies.
let owner: string | null = null;
const drafts = new Map<string, string>();
export function discardDrafts() {
  drafts.clear();
  owner = null;
}

export function useDraft(
  field:
    | `group:${string}`
    | `chat:${string}`
    | `command:${string}`
    | "projectName"
    | "adminTarget"
    | "adminRights"
    | "search",
) {
  const { subjectId } = useSession();
  const [value, set] = useState(() =>
    owner === subjectId ? (drafts.get(field) ?? "") : "",
  );
  function update(next: string) {
    if (owner !== subjectId) discardDrafts();
    owner = subjectId;
    if (subjectId) drafts.set(field, next);
    set(next);
  }
  return [value, update] as const;
}
