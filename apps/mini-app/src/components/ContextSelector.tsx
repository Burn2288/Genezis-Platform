import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";
import type { HomeProjectSummary } from "../api/types";

export interface ContextSelectorProps {
  disabled?: boolean;
  onProjectSelected?: (project: HomeProjectSummary) => void;
}

/**
 * Server-driven project context switcher.
 * Lists ONLY projects returned by `CR-03.home.context.v1` — zero client fixture selectors.
 */
export function ContextSelector({
  disabled = false,
  onProjectSelected,
}: ContextSelectorProps) {
  const { t } = useI18n();
  const { homeContext, activeProjectId, isOffline, selectProject } = useHome();

  const projects = homeContext?.projects ?? [];
  if (projects.length === 0) {
    return null;
  }

  return (
    <div className="context-selector-wrap">
      <label htmlFor="context-selector-input" className="field-label">
        {t.app.contextLabel}
      </label>
      <select
        id="context-selector-input"
        className="field-select"
        data-testid="context-selector"
        aria-label={t.app.contextLabel}
        value={activeProjectId ?? projects[0]?.project_id ?? ""}
        disabled={disabled || isOffline}
        onChange={(ev) => {
          const nextId = ev.target.value;
          const matched = projects.find((p) => p.project_id === nextId);
          void selectProject(nextId, matched?.community_id);
          if (matched) {
            onProjectSelected?.(matched);
          }
        }}
      >
        {projects.map((proj) => {
          const roleKey = proj.presentation_role as keyof typeof t.roles;
          const roleLabel = t.roles[roleKey]?.title ?? proj.presentation_role;
          return (
            <option key={proj.project_id} value={proj.project_id}>
              {proj.name} ({roleLabel})
            </option>
          );
        })}
      </select>
    </div>
  );
}

export default ContextSelector;
