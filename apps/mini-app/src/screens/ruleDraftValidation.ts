import type { RulePredicate, RuleSpec } from "../api/ruleEditor";

// Local structural checks only. CR-09 draft.save owns compilation and budgets.
export function validDraft(spec: RuleSpec): boolean {
  if (!spec.ruleId.trim() || spec.ruleId.trim() === "__new__" ||
      Array.from(spec.ruleId.trim()).length > 128 || /[<>\x00-\x1f\x7f-\x9f]/.test(spec.ruleId) ||
      !["MESSAGE", "JOIN_OBSERVED", "MODERATION_FACT"].includes(spec.trigger) ||
      !Number.isInteger(spec.priority ?? 0) || (spec.priority ?? 0) < 0 || spec.priority > 1000 ||
      spec.actions.length < 1 || spec.actions.length > 16 ||
      !spec.actions.every(a => a && (a.type === "restrict"
        ? Object.keys(a).length === 3 && a.dimension === "sendMessages" &&
          Number.isInteger(a.durationSeconds) && a.durationSeconds! >= 1 && a.durationSeconds! <= 2592000
        : Object.keys(a).length === 1 && (a.type === "warn" || a.type === "review")))) return false;

  let nodes = 0;
  let group = false;
  function visit(node: RulePredicate, depth: number): boolean {
    if (!node || depth > 8 || ++nodes > 128) return false;
    const { op, args, arg, field, value } = node;
    if (field === "fact.kind" && (value === "GROUP_MESSAGE_BURST" ||
        (Array.isArray(value) && value.includes("GROUP_MESSAGE_BURST")))) group = true;
    const keys = Object.keys(node).length;
    if (op === "all" || op === "any") return keys === 2 && Array.isArray(args) &&
      args.length > 0 && args.every(child => visit(child, depth + 1));
    if (op === "not") return keys === 2 && !!arg && visit(arg, depth + 1);
    if (keys !== 3 || typeof field !== "string" ||
        (field.startsWith("fact.") && spec.trigger !== "MODERATION_FACT") ||
        (["event.text", "event.contentType"].includes(field) && spec.trigger !== "MESSAGE")) return false;
    if (field === "fact.count") return ["eq", "lt", "lte", "gt", "gte"].includes(op) &&
      typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 128;
    if (["subject.isNewcomer", "subject.isBot", "fact.notificationEligible"].includes(field))
      return op === "eq" && typeof value === "boolean";
    if (!["event.text", "event.contentType", "event.type", "fact.kind"].includes(field)) return false;
    if (op === "in") return Array.isArray(value) && value.length > 0 && value.length <= 32 &&
      new Set(value).size === value.length && value.every(v => typeof v === "string" && Array.from(v).length <= 128);
    // Empty message patterns could match every message after a mode switch.
    if (field === "event.text" && (op === "contains" || op === "regex") &&
        typeof value === "string" && !value.trim()) return false;
    return typeof value === "string" && Array.from(value).length <= 256 &&
      (op === "eq" || op === "contains" || (op === "regex" && new TextEncoder().encode(value).length <= 256));
  }
  if (!visit(spec.predicate, 1)) return false;
  if (group) {
    const { op, args } = spec.predicate;
    if (op !== "all" || args?.length !== 2 || args[0].op !== "eq" ||
        args[0].field !== "fact.kind" || args[0].value !== "GROUP_MESSAGE_BURST" ||
        args[1].field !== "fact.count" || args[1].op !== "gte" ||
        typeof args[1].value !== "number" || args[1].value < 6 ||
        spec.actions.length !== 1 || spec.actions[0].type !== "review") return false;
  }
  return new TextEncoder().encode(JSON.stringify(spec)).length <= 32768;
}

// JSONB may reorder keys. Compare every property while retaining array order.
export function sameDraft(a: RuleSpec, b: RuleSpec): boolean {
  const key = (s: RuleSpec) => JSON.stringify({ ...s, priority: s.priority ?? 0 }, (_, value) =>
    value && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(Object.keys(value).sort().map(k => [k, value[k]])) : value);
  return key(a) === key(b);
}
