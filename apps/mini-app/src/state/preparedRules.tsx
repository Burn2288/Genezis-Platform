import {
  createContext,
  useCallback,
  useContext,
  useState,
  type Dispatch,
  type ReactNode,
  type SetStateAction,
} from "react";
import type { RuleSpec } from "../api/ruleEditor";

type Projects = ReadonlyMap<string, RuleSpec[]>;
type Store = [Projects, Dispatch<SetStateAction<Projects>>];

const PreparedRulesContext = createContext<Store | null>(null);

export function PreparedRulesProvider({ children }: { children: ReactNode }) {
  const store = useState<Projects>(() => new Map());
  return <PreparedRulesContext.Provider value={store}>{children}</PreparedRulesContext.Provider>;
}

export function usePreparedRules(projectId: string) {
  const shared = useContext(PreparedRulesContext);
  const local = useState<Projects>(() => new Map());
  const [projects, setProjects] = shared ?? local;

  const setDrafts = useCallback<Dispatch<SetStateAction<RuleSpec[]>>>((update) => {
    setProjects((previous) => {
      const current = previous.get(projectId) ?? [];
      const next = typeof update === "function" ? update(current) : update;
      if (next === current) return previous;
      return new Map(previous).set(projectId, next);
    });
  }, [projectId, setProjects]);

  return { drafts: projects.get(projectId) ?? [], setDrafts };
}
