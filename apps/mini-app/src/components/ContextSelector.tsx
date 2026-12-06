import { useI18n } from "../i18n";
import { DEV26_SHELL_COPY_EN } from "../i18n/en";
import { DEV26_SHELL_COPY_RU } from "../i18n/ru";
import { useHome } from "../state/homeContext";
import type { HomeProjectSummary } from "../api/types";

export interface ContextSelectorProps {
  disabled?: boolean;
  onProjectSelected?: (project: HomeProjectSummary) => void;
}

/**
 * Server-driven project context switcher.
 * Lists ONLY projects returned by `CR-03.home.context.v1` — zero client fixture selectors.
 * Displays an explicit wrapped full project title line below the select so long names
 * remain 100% readable at 320px without clipping or horizontal overflow.
 */
export function ContextSelector({
  disabled = false,
  onProjectSelected,
}: ContextSelectorProps) {
  const { locale, t } = useI18n();
  const { homeContext, activeProjectId, isOffline, selectProject } = useHome();
  const shellCopy = locale === "ru" ? DEV26_SHELL_COPY_RU : DEV26_SHELL_COPY_EN;

  const projects = homeContext?.projects ?? [];
  if (projects.length === 0) {
    return null;
  }

  const currentId = activeProjectId ?? projects[0]?.project_id ?? "";
  const activeProj = projects.find((p) => p.project_id === currentId) ?? projects[0];
  const activeRoleKey = activeProj?.presentation_role as keyof typeof t.roles;
  const activeRoleLabel = activeProj
    ? (t.roles[activeRoleKey]?.title ?? activeProj.presentation_role)
    : "";

  return (
    <div className="context-selector-wrap" data-testid="project-selector">
      <label htmlFor="context-selector-input" className="field-label">
        {t.app.contextLabel}
      </label>
      <select
        id="context-selector-input"
        className="field-select"
        data-testid="context-selector"
        aria-label={t.app.contextLabel}
        value={currentId}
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
      {activeProj && (
        <p className="context-selected-summary" data-testid="context-selected-full">
          {shellCopy.selectedProjectPrefix}: <strong>{activeProj.name}</strong> · {activeRoleLabel}
        </p>
      )}
    </div>
  );
}

export default ContextSelector;
