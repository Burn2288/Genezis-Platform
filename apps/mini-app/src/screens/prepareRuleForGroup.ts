import type { RuleProjectionResult, RuleSpec } from "../api/ruleEditor";
import { validDraft } from "./ruleDraftValidation";

export function prepareRuleForGroup(
  spec: RuleSpec,
  projectId: string,
  resourceId: string,
  projection: RuleProjectionResult,
): RuleSpec | null {
  if (!projectId.startsWith("ft-project-") || !projectId.slice("ft-project-".length).trim() ||
      !resourceId.trim() || resourceId !== resourceId.trim() ||
      spec.tenantId !== projectId || spec.resourceId !== "" || spec.version !== 1 ||
      spec.limitsVersion !== 2 || typeof spec.enabled !== "boolean" ||
      !Number.isInteger(spec.priority) || !validDraft(spec)) return null;

  const [group] = projection.resources;
  if (projection.tenant_id !== projectId || projection.resource_id !== resourceId ||
      projection.resources.length !== 1 || group.resource_id !== resourceId ||
      !["SUPERGROUP", "BASIC_GROUP", "DISCUSSION_GROUP"].includes(group.resource_type) ||
      !projection.permitted_actions.includes("rule.read") ||
      !projection.permitted_actions.includes("rule.draft")) return null;

  // RulesView selects UPDATE by the trimmed ID. A transfer must stay CREATE.
  const ruleId = spec.ruleId.trim();
  if (projection.rules.some(rule => rule.rule_id === ruleId || rule.resource_id !== resourceId ||
      rule.versions.some(v => v.spec.tenantId !== projectId || v.spec.resourceId !== resourceId)) ||
      [...projection.sample_events, ...projection.audit_log].some(event =>
        event.tenant_id !== projectId || event.resource_id !== resourceId)) return null;

  const copy = structuredClone({ ...spec, ruleId, resourceId });
  // The group ID also counts toward the serialized draft size limit.
  return validDraft(copy) ? copy : null;
}
