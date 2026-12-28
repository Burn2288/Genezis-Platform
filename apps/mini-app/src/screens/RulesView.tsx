/**
 * DEV-34 S3 Rule Editor, Dry-Run Preview & Version Lifecycle Workspace (`/app/rules`).
 *
 * Server-backed workspace wired to all 7 DEV-34 contracts + CR-14 Step-Up:
 * - `CR-09.rule.projection.v1`, `CR-09.rule.list.v1`, `CR-09.rule.preview.v1`
 * - `CR-09.rule.draft.save.v1` (`CREATE` / `UPDATE`)
 * - `CR-09.rule.{publish,rollback,disable}.v1` (Step-Up guarded, monotonic history)
 * - `CR-14.assurance.browser.{start,complete}.v1` + `CR-14.assurance.establish.v1`
 *
 * Maintains a single canonical `RuleSpec` across Simple and Advanced JSON modes
 * without overwriting unsupported predicates, resets
 * transient banners on locale switch (`ru <-> en`), and stays overflow-safe at 320px.
 */
import { prepareDevice, confirmDevice, bindDevice, proveDevice } from "../api/ftConnection";
import { RuleAutomation, useQueueAccess } from "../components/CommandGroups";
import "./RuleAutomation.css";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { sameDraft, validDraft } from "./ruleDraftValidation";
import { usePreparedRules } from "../state/preparedRules";
import { prepareRuleForGroup } from "./prepareRuleForGroup";
import { PreparedRulePicker } from "../components/PreparedRulePicker";
import { isApiError, newRequestId } from "../api/client";
import {
  disableRuleVersion,
  fetchRuleProjection,
  mintRuleStepUpProof, personalRuleRequest, sendPersonalRule,
  previewRuleDryRun,
  publishRuleVersion,
  rollbackRuleVersion,
  saveRuleDraft,
  type RuleDetailWire,
  type RuleProjectionResult,
  type RuleSpec,
  type RuleStepUpCommandId,
  type RuleWriteMode,
} from "../api/ruleEditor";
import type { ApiError } from "../api/types";
import { useSession } from "../state/sessionContext";
import { useI18n } from "../i18n";
import {
  RULE_EDITOR_COPY,
  formatEvaluationLabel,
  formatRuleStateLabel,
} from "../i18n/ruleEditorCopy";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { RuleSentence, RuleSimpleEditorPanel, simpleConditions, invalidSimpleText, validPriority } from "../components/RuleSimpleEditorPanel";
import { RuleAdvancedEditorPanel } from "../components/RuleAdvancedEditorPanel";
import { noticeMessage } from "../api/ftCommands";
import { ftRequest } from "../api/ftRequest";
import { RulePreviewAndHistoryPanel, type RuleSection } from "../components/RulePreviewAndHistoryPanel";

export interface RulesViewProps {
  locale: "ru" | "en";
  activeTenantId: string;
  subjectId: string;
  permittedActions: readonly string[];
  onGoModeration?: () => void;
  initialBotId?: string;
  personalResourceId?: string;
  communityId?: string;
}

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";
type EditorMode = "SIMPLE" | "ADVANCED";

const NEW_RULE_SENTINEL = "__new__";

function makeDefaultDraftSpec(tenantId: string, resourceId: string): RuleSpec {
  return {
    ruleId: tenantId.startsWith("ft-project-") ? newRequestId("rule") : "rule-custom-draft-1",
    tenantId,
    resourceId,
    version: 1,
    enabled: true,
    trigger: "MESSAGE",
    predicate: {
      op: "contains",
      field: "event.text",
      value: "http://",
    },
    actions: [{ type: "warn" }],
    limitsVersion: 2,
    priority: 50,
  };
}

function cloneRuleSpec(spec: RuleSpec): RuleSpec {
  return JSON.parse(JSON.stringify(spec)) as RuleSpec;
}

function computeIsComplexPredicate(spec: RuleSpec): boolean {
  return !simpleConditions(spec) || spec.actions.length !== 1 ||
    !["warn", "review", "restrict"].includes(spec.actions[0]?.type);
}

function extractLatestSpec(
  rule: RuleDetailWire | null,
  tenantId: string,
  resourceId: string,
): RuleSpec {
  if (!rule || rule.versions.length === 0) {
    return makeDefaultDraftSpec(tenantId, resourceId);
  }
  const exact =
    rule.versions.find((v) => v.version === rule.current_version) ??
    rule.versions[rule.versions.length - 1];
  return cloneRuleSpec(exact.spec);
}

// Mount only for the active personal project. A new actor/resource starts
// a fresh editor and must obtain its own projection before any write.
export function PersonalRuleEditor({ locale, projectId, resourceId, subjectId }: {
  locale: "ru" | "en"; projectId: string; resourceId: string; subjectId: string;
}) {
  if (!projectId.startsWith("ft-project-") || !resourceId.trim() || !subjectId) return null;
  return <RulesView key={JSON.stringify([subjectId, projectId, resourceId])}
    locale={locale} activeTenantId={projectId} subjectId={subjectId}
    personalResourceId={resourceId} permittedActions={[]} />;
}

// No resource selector or server capabilities are synthesized before connection.
export function PersonalRulePreparation({ projectId, projectName }: {
  projectId: string; projectName: string;
}) {
  const { locale } = useI18n();
  const { authenticated, operatorUI, loading, subjectId, sessionKey } = useSession();
  if (!authenticated || !operatorUI || loading || !subjectId || !sessionKey ||
      !projectId.startsWith("ft-project-") || !projectName.trim()) return null;
  return <details className="r4-card">
    <summary style={{cursor: "pointer", paddingBlock: 12}}>{locale === "ru" ? "Подготовить правила" : "Prepare rules"}</summary>
    <RuleWorkspace key={JSON.stringify([sessionKey, subjectId, projectId])} localOnly
      activeTenantId={projectId} subjectId={subjectId} locale={locale} permittedActions={[]} />
  </details>;
}

export function RulesView(props: RulesViewProps) {
  const { sessionKey } = useSession();
  if (props.activeTenantId.startsWith("ft-project-") && !props.personalResourceId) {
    return <RuleAutomation tenant={props.activeTenantId} community={props.communityId ?? ""}
      ru={props.locale === "ru"} subject={props.subjectId} initialBotId={props.initialBotId}
      key={JSON.stringify([sessionKey, props.subjectId, props.activeTenantId, props.communityId, props.initialBotId])}
      renderRules={(id, group, bot, dirty) => <RuleWorkspace executor={{ group, bot, dirty }} {...props} key={id} personalResourceId={id} localOnly={false} />} />;
  }
  return <RuleWorkspace {...props} localOnly={false} />;
}

function groupAccessHint(ru: boolean) {
  return ru
    ? "Доступ отклонён. Выберите «К подключению» → «Повторно проверить права», затем повторите действие."
    : "Access denied. Select “Back to connection” → “Check permissions again”, then try again.";
}

function RuleWorkspace(props: RulesViewProps & { localOnly: boolean; executor?: { group: string; bot: string; dirty: { current: boolean } } }) {
  const { localOnly } = props;
  const session = useSession();
  const { drafts, setDrafts } = usePreparedRules(props.activeTenantId);
  const pinned = props.personalResourceId;
  const ruleName = (id: string, index: number) =>
    pinned && /^rule-[0-9a-f-]{36}$/i.test(id)
      ? (props.locale === "ru" ? "Правило " : "Rule ") + (index + 1)
      : id;
  const { locale, activeTenantId, permittedActions, onGoModeration } = props;
  const { translateErrorCode } = useI18n();
  const copy = RULE_EDITOR_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<RuleProjectionResult | null>(null);
  const [selectedResourceId, setSelectedResourceId] = useState<string>("");
  const [selectedRuleId, setSelectedRuleId] = useState<string>("");
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  // Canonical single RuleSpec draft + Simple/Advanced view state
  const [editorMode, setEditorMode] = useState<EditorMode>("SIMPLE");
  const [draftSpec, setDraftSpec] = useState<RuleSpec>(() =>
    makeDefaultDraftSpec(activeTenantId, pinned ?? ""),
  );
  const [advancedJsonText, setAdvancedJsonText] = useState<string>(() =>
    JSON.stringify(draftSpec, null, 2),
  );
  const [advancedJsonError, setAdvancedJsonError] = useState<string | null>(null);

  // Preview & Step-Up state
  const [previewVersion, setPreviewVersion] = useState<number | null>(null);
  const [selectedSampleIds, setSelectedSampleIds] = useState<string[]>([]);
  const [previewOutcome, setPreviewOutcome] = useState<{
    rule_id: string;
    version: number;
    state: string;
    evaluation: string;
  } | null>(null);
  const [stepUpProofId, setStepUpProofId] = useState<string>("");

  const pending = useRef<{
    command: RuleStepUpCommandId;
    request: ReturnType<typeof personalRuleRequest>;
    challenge: Awaited<ReturnType<typeof confirmDevice>>;
  } | null>(null);
  const generation = useRef(0);

  // Action feedback & error banners
  const [mutating, setMutating] = useState<boolean>(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [step, move] = useState(-1);
  const [section, setSection] = useState<RuleSection>("check");
  const localEdit = useRef(false);
  const edited = props.executor?.dirty ?? localEdit;
  const errorPanel = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (pinned && error && !mutating) errorPanel.current?.scrollIntoView?.({ block: "center" });
  }, [error, mutating, pinned]);

  const selectedResourceRef = useRef<string>("");
  const selectedRuleRef = useRef<string>("");
  const prevTenantRef = useRef<string>(activeTenantId);

  // Clear transient banners on locale switch so RU text never leaks into EN.
  useEffect(() => {
    setFeedback(null);
    setError(null);
    setAdvancedJsonError(null);
  }, [locale]);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      selectedResourceRef.current = "";
      selectedRuleRef.current = "";
      setSelectedResourceId("");
      setSelectedRuleId("");
      setPreviewOutcome(null);
      setStepUpProofId("");
      setFeedback(null);
      setError(null);
      setAdvancedJsonError(null);
      const fresh = makeDefaultDraftSpec(activeTenantId, pinned ?? "");
      setDraftSpec(fresh);
      setAdvancedJsonText(JSON.stringify(fresh, null, 2));
    }
  }, [activeTenantId]);

  const mapActionError = useCallback(
    (err: unknown): string => {
      if (!isApiError(err)) {
        if (pinned && err instanceof Error && err.message === "403") return groupAccessHint(locale === "ru");
        return copy.errors.genericActionError;
      }
      if (err.offline || err.code === "NETWORK_OFFLINE") {
        return copy.errors.offlineReadOnly;
      }
      switch (err.code) {
        case "RULE_INVALID":
        case "INVALID_RULE_SPEC":
        case "INVALID_RULE_SCOPE":
          return copy.errors.invalidRuleSpec;
        case "STEP_UP_REQUIRED":
          return copy.errors.stepUpRequired;
        case "STEP_UP_EXPIRED":
        case "CHALLENGE_EXPIRED":
          return copy.errors.stepUpExpired;
        case "STEP_UP_PROOF_ALREADY_CONSUMED":
          return copy.errors.stepUpConsumed;
        case "VERSION_CONFLICT":
        case "CREATE_EXPECTED_VERSION_CONFLICT":
          return copy.errors.versionConflict;
        case "INVALID_STATE":
          return copy.errors.invalidState;
        case "FORBIDDEN":
          return pinned && err.httpStatus === 403 ? groupAccessHint(locale === "ru") : copy.errors.forbiddenAction;
        default:
          return translateErrorCode(err.code);
      }
    },
    [copy.errors, locale, pinned, translateErrorCode],
  );

  const parseAdvancedJsonToSpec = useCallback(
    (
      rawText: string,
      fallbackResourceId: string,
    ): { readonly ok: true; readonly spec: RuleSpec } | { readonly ok: false; readonly message: string } => {
      let parsed: unknown;
      try {
        parsed = JSON.parse(rawText);
      } catch {
        return { ok: false, message: copy.errors.invalidJsonSyntax };
      }

      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        return { ok: false, message: copy.errors.invalidRuleShape };
      }
      const obj = parsed as Record<string, unknown>;
      const ruleId = typeof obj.ruleId === "string" ? obj.ruleId.trim() : "";
      const trigger = typeof obj.trigger === "string" ? obj.trigger.trim() : "";
      const predicate = obj.predicate;
      const actions = obj.actions;
      const limitsVersion = obj.limitsVersion;

      if (
        Object.keys(obj).some(k => !["ruleId", "tenantId", "resourceId", "version", "enabled",
          "trigger", "predicate", "actions", "limitsVersion", "priority"].includes(k)) ||
        obj.tenantId !== activeTenantId || obj.resourceId !== fallbackResourceId ||
        typeof obj.enabled !== "boolean" || typeof obj.version !== "number" ||
        !Number.isSafeInteger(obj.version) || obj.version < 1 ||
        ruleId.length === 0 ||
        trigger.length === 0 ||
        !predicate ||
        typeof predicate !== "object" ||
        Array.isArray(predicate) ||
        typeof (predicate as Record<string, unknown>).op !== "string" ||
        !Array.isArray(actions) ||
        limitsVersion !== 2
      ) {
        return { ok: false, message: copy.errors.invalidRuleShape };
      }

      const priority = obj.priority === undefined ? 0 : obj.priority;
      if (!validPriority(priority)) return { ok: false, message: copy.errors.invalidRuleShape };
      const normalized: RuleSpec = {
        ruleId,
        tenantId: activeTenantId,
        resourceId: fallbackResourceId,
        version: obj.version,
        enabled: obj.enabled,
        trigger,
        predicate: predicate as RuleSpec["predicate"],
        actions: actions as RuleSpec["actions"],
        limitsVersion: 2,
        priority,
      };
      if (!validDraft(normalized)) return { ok: false, message: copy.errors.invalidRuleShape };
      return { ok: true, spec: normalized };
    },
    [activeTenantId, copy.errors.invalidJsonSyntax, copy.errors.invalidRuleShape],
  );

  const loadWorkspace = useCallback(
    async (opts?: {
      readonly resourceId?: string;
      readonly preferredRuleId?: string;
      readonly syncDraftFromServer?: boolean;
      readonly silent?: boolean;
      readonly signal?: AbortSignal;
    }) => {
      if (!opts?.silent) {
        setPhase("LOADING");
      }
      setLoadError(null);

      const reqResourceId =
        opts && "resourceId" in opts
          ? (opts.resourceId ?? "")
          : selectedResourceRef.current;

      try {
        const res = await fetchRuleProjection(activeTenantId, {
          resourceId: pinned ?? (reqResourceId || undefined),
          signal: opts?.signal,
        });
        if (opts?.signal?.aborted) {
          return;
        }
        const proj = res.result;
        if (pinned && (proj.tenant_id !== activeTenantId || proj.resource_id !== pinned ||
            proj.resources.length !== 1 || proj.resources[0].resource_id !== pinned ||
            !["SUPERGROUP", "BASIC_GROUP", "DISCUSSION_GROUP"].includes(proj.resources[0].resource_type) ||
            !proj.permitted_actions.includes("rule.read") ||
            new Set(proj.rules.map(r => r.rule_id)).size !== proj.rules.length ||
            new Set(proj.sample_events.map(e => e.id)).size !== proj.sample_events.length ||
            proj.rules.some((r) => r.resource_id !== pinned || !r.rule_id || r.rule_id === NEW_RULE_SENTINEL ||
              !r.versions.some(v => v.version === r.current_version && v.state === r.latest_state) ||
              new Set(r.versions.map(v => v.version)).size !== r.versions.length ||
              r.versions.some((v) => v.rule_id !== r.rule_id || !Number.isSafeInteger(v.version) || v.version < 1 ||
              v.spec.tenantId !== activeTenantId || v.spec.resourceId !== pinned ||
              v.spec.ruleId !== r.rule_id || v.spec.version !== v.version)) ||
            [...proj.sample_events, ...proj.audit_log].some((e) =>
              e.tenant_id !== activeTenantId || e.resource_id !== pinned))) {
          throw new Error("RULE_SCOPE_MISMATCH");
        }
        setPreviewOutcome(null);
        setPreviewVersion(null);
        setProjection(proj);
        selectedResourceRef.current = proj.resource_id;
        setSelectedResourceId(proj.resource_id);

        const targetRuleId = (() => {
          if (opts?.preferredRuleId === NEW_RULE_SENTINEL) {
            return NEW_RULE_SENTINEL;
          }
          if (
            opts?.preferredRuleId &&
            proj.rules.some((r) => r.rule_id === opts.preferredRuleId)
          ) {
            return opts.preferredRuleId;
          }
          if (
            selectedRuleRef.current &&
            selectedRuleRef.current !== NEW_RULE_SENTINEL &&
            proj.rules.some((r) => r.rule_id === selectedRuleRef.current)
          ) {
            return selectedRuleRef.current;
          }
          return proj.rules[0]?.rule_id ?? NEW_RULE_SENTINEL;
        })();

        const changedRule = selectedRuleRef.current !== targetRuleId;
        selectedRuleRef.current = targetRuleId;
        setSelectedRuleId(targetRuleId);

        if (opts?.syncDraftFromServer !== false || changedRule) {
          const matchedRule =
            proj.rules.find((r) => r.rule_id === targetRuleId) ?? null;
          const nextSpec =
            targetRuleId === NEW_RULE_SENTINEL
              ? makeDefaultDraftSpec(activeTenantId, proj.resource_id)
              : extractLatestSpec(matchedRule, activeTenantId, proj.resource_id);
          edited.current = false;
          setDraftSpec(nextSpec);
          setAdvancedJsonText(JSON.stringify(nextSpec, null, 2));
          setAdvancedJsonError(null);
        }

        setSelectedSampleIds((prev) => {
          const validPrev = prev.filter((id) =>
            proj.sample_events.some((ev) => ev.id === id),
          );
          if (validPrev.length > 0) {
            return validPrev;
          }
          return proj.sample_events.length > 0 ? [proj.sample_events[0].id] : [];
        });

        setPhase("READY");
        announce(`${copy.announcements.loadedPrefix} ${proj.rules.length}`);
        return proj;
      } catch (err) {
        if (opts?.signal?.aborted) {
          return;
        }
        if (pinned) setProjection(null);
        if (isApiError(err)) {
          setLoadError(err);
          if (err.offline || err.code === "NETWORK_OFFLINE") {
            setPhase("OFFLINE_LIMITED");
            return;
          }
          if (err.code === "FORBIDDEN" || err.httpStatus === 403) {
            setPhase("FORBIDDEN");
            return;
          }
        } else {
          setLoadError({
            code: "INVALID_REQUEST",
            retryable: true,
          });
        }
        setPhase("ERROR");
      }
    },
    [activeTenantId, announce, copy.announcements.loadedPrefix, pinned],
  );

  useEffect(() => {
    if (localOnly) return;
    const controller = new AbortController();
    void loadWorkspace({ syncDraftFromServer: true, signal: controller.signal });
    return () => {
      controller.abort();
    };
  }, [loadWorkspace, localOnly]);

  const effectivePermitted = useMemo(() => {
    if (pinned) return new Set((projection?.permitted_actions ?? [])
      .filter((a) => a === "rule.read" || a === "rule.draft" || a === "rule.preview" ||
        a === "rule.publish" || a === "rule.disable" || a === "rule.rollback"));
    const set = new Set<string>(permittedActions);
    if (projection) {
      for (const action of projection.permitted_actions) {
        set.add(action);
      }
    }
    return set;
  }, [permittedActions, projection, pinned]);

  const canDraft = effectivePermitted.has("rule.draft");
  const canPreview = effectivePermitted.has("rule.preview");
  const canPublish = effectivePermitted.has("rule.publish");
  const canRollback = effectivePermitted.has("rule.rollback");
  const canDisable = effectivePermitted.has("rule.disable");
  const isOffline = phase === "OFFLINE_LIMITED";

  const activeResourceId =
    pinned || selectedResourceId || projection?.resource_id || "";

  const activeRule = useMemo<RuleDetailWire | null>(() => {
    if (!projection || selectedRuleId === NEW_RULE_SENTINEL) {
      return null;
    }
    return projection.rules.find((r) => r.rule_id === selectedRuleId) ?? null;
  }, [projection, selectedRuleId]);

  const isComplexPredicate = useMemo(
    () => computeIsComplexPredicate(draftSpec),
    [draftSpec],
  );

  const parsedDraft = editorMode === "ADVANCED"
    ? parseAdvancedJsonToSpec(advancedJsonText, activeResourceId) : null;
  const candidate = parsedDraft ? (parsedDraft.ok ? parsedDraft.spec : null) : draftSpec;
  const correctId = !pinned || (activeRule ? candidate?.ruleId.trim() === activeRule.rule_id
    : !projection?.rules.some(r => r.rule_id === candidate?.ruleId.trim()));
  const valid = correctId && !!candidate && validDraft(candidate) &&
    (editorMode !== "SIMPLE" || isComplexPredicate || !invalidSimpleText(draftSpec));
  const saved = activeRule?.versions.find(v => v.version === activeRule.current_version);
  const savedMatches = valid && !!saved && !!candidate && sameDraft(saved.spec, candidate);
  // The preview target is independent of the draft and of lifecycle CAS.
  const previewTarget = previewVersion === null ? saved :
    activeRule?.versions.find(v => v.version === previewVersion);
  const manualReady = !localOnly && session.operatorUI && session.authenticated && !session.loading &&
    session.sessionKey && props.subjectId && session.subjectId === props.subjectId &&
    activeTenantId.startsWith("ft-project-") && pinned?.trim() && selectedResourceId === pinned &&
    phase === "READY" && canPublish && effectivePermitted.has("rule.read") &&
    activeRule?.resource_id === pinned && savedMatches && saved && previewTarget === saved &&
    activeRule.published_version === saved.version && saved.state === "PUBLISHED" &&
    saved.spec.enabled === true && saved.spec.trigger === "MESSAGE" &&
    saved.spec.actions.length === 1 && saved.spec.actions[0]?.type === "review";
  const queueAccess = useQueueAccess(activeTenantId);
  const warningReady = queueAccess && !localOnly && pinned?.trim() && activeTenantId.startsWith("ft-project-") &&
    phase === "READY" && canPublish && effectivePermitted.has("rule.read") &&
    activeRule?.resource_id === pinned && savedMatches && saved && previewTarget === saved &&
    saved.state === "PUBLISHED" && saved.spec.enabled && saved.spec.trigger === "MODERATION_FACT" &&
    saved.spec.actions.length === 1 && saved.spec.actions[0]?.type === "warn";
  const poll = useRef<AbortController | null>(null);
  const [pollStatus, setPollStatus] = useState("");
  useEffect(() => {
    setPollStatus("");
    return () => poll.current?.abort();
  }, [activeTenantId, pinned, selectedRuleId, saved?.version, warningReady, props.subjectId]);

  async function pollPublishedWarning() {
    if (!warningReady || !activeRule || !saved || !pinned || mutating || poll.current) return;
    const controller = new AbortController();
    const { signal } = controller;
    poll.current = controller;
    setMutating(true);
    setPollStatus("");
    setFeedback(null);
    setError(null);
    try {
      const { status } = await ftRequest<{ status: string }>("commands", {
        op: "poll_published_warning", project_id: activeTenantId, resource_id: pinned,
        rule_id: activeRule.rule_id, rule_version: saved.version,
      }, signal);
      if (signal.aborted || selectedRuleRef.current !== activeRule.rule_id) return;
      setPollStatus(status || "UNKNOWN");
      await loadWorkspace({ resourceId: pinned, preferredRuleId: activeRule.rule_id,
        syncDraftFromServer: false, silent: true, signal });
    } catch {
      if (!signal.aborted) setPollStatus("UNKNOWN");
    } finally {
      poll.current = null;
      setMutating(false);
    }
  }

  const ru = locale === "ru";
  function pollMessage(status: string) {
    switch (status) {
      case "NO_PROVIDER_UPDATE": return ru ? "Новых обновлений нет." : "No new updates.";
      case "FT_NOTICE_SENT":
      case "FT_NOTICE_UNKNOWN": return noticeMessage(status, ru);
      case "FT_COMMAND_SENT": return ru ? "Ответ на команду отправлен." : "Command reply sent.";
      case "FT_COMMAND_UNKNOWN": return ru ? "Доставка ответа не подтверждена." : "Command reply delivery is unconfirmed.";
      case "FT_COMMAND_IGNORED": return ru ? "Команда пропущена." : "Command ignored.";
      case "MEMBERSHIP_OBSERVED": return ru ? "Получены сведения об участии. Оценка правила не подтверждена." : "Membership observed. Rule evaluation is unconfirmed.";
      case "POLICY_EVALUATED": return ru ? "Правило проверено. Доставка не подтверждена."
        : "Rule evaluated. Delivery is unconfirmed.";
      case "EVALUATION_REPLAY": return ru ? "Это обновление уже проверено." : "Update already evaluated.";
      default: return ru ? "Результат неизвестен. Проверьте историю." : "Outcome unknown. Check history.";
    }
  }

  const previewReady = canPreview && savedMatches && !!previewTarget && !isOffline &&
    (pinned ? selectedSampleIds.length === 1 : selectedSampleIds.length > 0) &&
    selectedSampleIds.every(id => projection?.sample_events.some(event => event.id === id));

  const rollbackTargets = activeRule?.versions.filter(v => v.state === "PUBLISHED" && v.spec.enabled &&
    v.version < activeRule.current_version && validDraft(v.spec)) ?? [];
  const rollbackReady = canRollback && (!pinned || (canPublish && savedMatches && rollbackTargets.length > 0 &&
    Number.isSafeInteger((activeRule?.current_version ?? 0) + 1)));
  const publishReady = canPublish && savedMatches && saved?.state === "DRAFT";
  const disableReady = canDisable && !!saved && saved.state !== "DISABLED" &&
    !!candidate && sameDraft(saved.spec, candidate);

  useEffect(() => {
    setStepUpProofId("");
    return () => { generation.current++; pending.current = null; };
  }, [projection, selectedRuleId, draftSpec, advancedJsonText]);

  const handleSelectResource = (nextResourceId: string) => {
    selectedResourceRef.current = nextResourceId;
    selectedRuleRef.current = "";
    setSelectedResourceId(nextResourceId);
    setSelectedRuleId("");
    setPreviewOutcome(null);
    setFeedback(null);
    setError(null);
    void loadWorkspace({
      resourceId: nextResourceId,
      syncDraftFromServer: true,
      silent: true,
    });
  };

  const handleSelectRule = (nextRuleId: string) => {
    setPreviewVersion(null);
    selectedRuleRef.current = nextRuleId;
    setSelectedRuleId(nextRuleId);
    setPreviewOutcome(null);
    setFeedback(null);
    setError(null);
    setAdvancedJsonError(null);

    if (nextRuleId === NEW_RULE_SENTINEL) {
      const fresh = makeDefaultDraftSpec(activeTenantId, activeResourceId);
      setDraftSpec(fresh);
      setAdvancedJsonText(JSON.stringify(fresh, null, 2));
      return;
    }

    const found = projection?.rules.find((r) => r.rule_id === nextRuleId) ?? null;
    const nextSpec = extractLatestSpec(found, activeTenantId, activeResourceId);
    setDraftSpec(nextSpec);
    setAdvancedJsonText(JSON.stringify(nextSpec, null, 2));
  };

  const handleSwitchToAdvanced = () => {
    if (editorMode === "ADVANCED") return;
    setAdvancedJsonText(JSON.stringify(draftSpec, null, 2));
    setAdvancedJsonError(null);
    setEditorMode("ADVANCED");
  };

  const handleSwitchToSimple = () => {
    if (editorMode === "SIMPLE") {
      return;
    }
    const parsed = parseAdvancedJsonToSpec(advancedJsonText, activeResourceId);
    if (!parsed.ok) {
      setAdvancedJsonError(parsed.message);
      return;
    }
    setDraftSpec(parsed.spec);
    setAdvancedJsonError(null);
    setEditorMode("SIMPLE");
  };

  const handleSimpleSpecChange = (next: RuleSpec) => {
    edited.current = true;
    setPreviewOutcome(null);
    setFeedback(null);
    setDraftSpec(next);
    setAdvancedJsonText(JSON.stringify(next, null, 2));
    setAdvancedJsonError(null);
  };

  const handleAdvancedTextChange = (next: string) => {
    edited.current = true;
    setPreviewOutcome(null);
    setFeedback(null);
    setAdvancedJsonText(next);
    setAdvancedJsonError(null);
  };

  const handleFormatJson = () => {
    const parsed = parseAdvancedJsonToSpec(advancedJsonText, activeResourceId);
    if (!parsed.ok) {
      setAdvancedJsonError(parsed.message);
      return;
    }
    setAdvancedJsonText(JSON.stringify(parsed.spec, null, 2));
    setAdvancedJsonError(null);
    setFeedback(copy.feedback.jsonFormatted);
  };

  const handleApplyJson = () => {
    const parsed = parseAdvancedJsonToSpec(advancedJsonText, activeResourceId);
    if (!parsed.ok) {
      setAdvancedJsonError(parsed.message);
      return;
    }
    setDraftSpec(parsed.spec);
    setAdvancedJsonText(JSON.stringify(parsed.spec, null, 2));
    setAdvancedJsonError(null);
    setError(null);
    setFeedback(copy.feedback.jsonApplied);
  };

  const handleSaveDraft = async () => {
    if (isOffline || mutating || !canDraft || !valid) {
      return;
    }

    let specToUse = draftSpec;
    if (editorMode === "ADVANCED") {
      const parsed = parseAdvancedJsonToSpec(advancedJsonText, activeResourceId);
      if (!parsed.ok) {
        setAdvancedJsonError(parsed.message);
        setError(parsed.message);
        return;
      }
      specToUse = parsed.spec;
      setDraftSpec(parsed.spec);
      setAdvancedJsonError(null);
    }

    const cleanRuleId = specToUse.ruleId.trim();
    if (!cleanRuleId || (pinned && (specToUse.resourceId !== pinned ||
        specToUse.tenantId !== activeTenantId || projection?.resource_id !== pinned))) {
      setError(copy.errors.invalidRuleShape);
      return;
    }

    const existing =
      projection?.rules.find((r) => r.rule_id === cleanRuleId) ?? null;
    const writeMode: RuleWriteMode = existing ? "UPDATE" : "CREATE";
    const expectedVersion = existing ? Math.max(1, existing.current_version) : 1;
    const targetRuleVersion = existing ? existing.current_version + 1 : 1;

    const canonicalSpec: RuleSpec = {
      ...specToUse,
      ruleId: cleanRuleId,
      tenantId: activeTenantId,
      resourceId: specToUse.resourceId.trim() || activeResourceId,
      version: targetRuleVersion,
      limitsVersion: 2,
    };

    setMutating(true);
    setFeedback(null);
    setError(null);

    try {
      const res = await saveRuleDraft(activeTenantId, {
        ruleId: cleanRuleId,
        ruleVersion: targetRuleVersion,
        rule: canonicalSpec,
        writeMode,
        expectedVersion,
        resourceId: canonicalSpec.resourceId,
      });
      setPreviewOutcome(null);
      const read = await loadWorkspace({
        resourceId: activeResourceId,
        preferredRuleId: res.result.rule_id,
        syncDraftFromServer: true,
        silent: true,
      });
      if (!read?.rules.some((r) => r.rule_id === cleanRuleId &&
          r.current_version === targetRuleVersion && r.resource_id === activeResourceId &&
          r.versions.some((v) => v.version === targetRuleVersion && v.state === "DRAFT" &&
            sameDraft(v.spec, canonicalSpec)))) {
        setError(locale === "ru" ? "Сохранение не подтверждено. Обновите список правил." :
          "Save not confirmed. Refresh the rules list.");
        return;
      }
      setPreviewVersion(null);
      setFeedback(`${copy.feedback.draftSavedPrefix} v${res.result.version}`);
      announce(copy.announcements.draftSaved);
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({
          resourceId: activeResourceId,
          preferredRuleId: cleanRuleId,
          syncDraftFromServer: true,
          silent: true,
        });
      }
      setError(mapActionError(err));
    } finally {
      setMutating(false);
    }
  };

  const handleToggleSampleId = (id: string) => {
    setPreviewOutcome(null);
    setFeedback(null);
    setSelectedSampleIds((prev) => pinned ? [id] :
      prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id],
    );
  };

  const handleRunPreview = async () => {
    if (!previewReady || mutating || !activeRule || !previewTarget) {
      return;
    }
    setMutating(true);
    setFeedback(null);
    setError(null);

    try {
      setPreviewOutcome(null);
      const res = await previewRuleDryRun(activeTenantId, {
        ruleId: activeRule.rule_id,
        ruleVersion: previewTarget.version,
        sampleEventIds: selectedSampleIds,
        resourceId: activeRule.resource_id,
      });
      if (res.result.rule_id !== activeRule.rule_id || res.result.version !== previewTarget.version ||
          res.result.state !== previewTarget.state ||
          !["MATCH", "NO_MATCH", "NOT_EVALUATED", "STOPPED"].includes(res.result.evaluation)) {
        throw new Error("RULE_PREVIEW_RESULT_MISMATCH");
      }
      setPreviewOutcome(res.result);
      setFeedback(
        `${copy.feedback.previewCompletedPrefix} ${formatEvaluationLabel(res.result.evaluation, copy)}`,
      );
      announce(copy.announcements.previewCompleted);
    } catch (err) {
      setError(mapActionError(err));
    } finally {
      setMutating(false);
    }
  };

  const handleMintStepUpProof = async (commandId: RuleStepUpCommandId, targetVersion?: number) => {
    if (isOffline || mutating || !activeRule) return;
    if (commandId === "CR-09.rule.publish.v1" ? !publishReady :
        commandId === "CR-09.rule.disable.v1" ? !disableReady : !rollbackReady) return;
    const rollback = commandId === "CR-09.rule.rollback.v1";
    if (pinned && rollback && !rollbackTargets.some(v => v.version === targetVersion)) return;
    setMutating(true);
    setStepUpProofId("");
    setFeedback(null);
    setError(null);

    try {
      if (pinned) {
        const epoch = ++generation.current;
        pending.current = null;
        const request = personalRuleRequest(activeTenantId, pinned, activeRule.rule_id,
          activeRule.current_version, rollback ? targetVersion! : activeRule.current_version);
        const device = await prepareDevice(props.subjectId, activeTenantId);
        if (generation.current !== epoch) return;
        const challenge = await confirmDevice(device, commandId, request);
        if (generation.current !== epoch) return;
        pending.current = { command: commandId, request, challenge };
        // The panel holds only the local review handle. Proof is minted on final click.
        setStepUpProofId(request.request_id);
        if (challenge.enrolling) setFeedback(locale === "ru"
          ? "При подтверждении устройство будет привязано к проекту."
          : "Confirming will link this device to the project.");
        return;
      }
      const proofId = await mintRuleStepUpProof(activeTenantId, commandId, activeRule.rule_id);
      setStepUpProofId(proofId);
      setFeedback(copy.feedback.stepUpMinted);
    } catch (err) {
      setError(mapActionError(err));
    } finally {
      setMutating(false);
    }
  };

  const signAndSend = async (command: RuleStepUpCommandId, source: number, handle: string) => {
    const review = pending.current;
    pending.current = null;
    if (!pinned || !activeRule || !review || review.command !== command) throw Error();
    const { request, challenge } = review;
    const epoch = generation.current;
    const live = () => generation.current === epoch && Date.now() < challenge.expires;
    if (!live() || request.request_id !== handle || request.scope.tenant_id !== activeTenantId ||
        request.scope.resource_id !== pinned || activeRule.resource_id !== pinned ||
        request.input.rule_id !== activeRule.rule_id || request.input.rule_version !== source ||
        request.expected_version !== activeRule.current_version) throw Error();
    if (challenge.enrolling) await bindDevice(challenge.device);
    if (!live()) throw Error();
    const proof = await proveDevice(challenge.device, command, request,
      challenge.challenge, challenge.expires, live);
    if (!live()) throw Error();
    return sendPersonalRule(command, request, proof);
  };

  function mapPublicationError(err: unknown): string {
    if (isApiError(err) && err.httpStatus === 403 && err.code === "QUOTA_EXCEEDED" &&
        !err.offline && !err.unknown) {
      return ru
        ? "Версия не опубликована. Проверьте лимит правил и доступность модуля «Правила»."
        : "The version was not published. Check the rule limit and whether the Rules module is available.";
    }
    return mapActionError(err);
  }

  const changeLifecycle = async (publish: boolean, proofId: string) => {
    if (isOffline || mutating || !activeRule || !saved || !proofId ||
        proofId !== stepUpProofId.trim() || !(publish ? publishReady : disableReady)) return;
    const { rule_id: ruleId, current_version: current, resource_id: resourceId } = activeRule;
    const state = publish ? "PUBLISHED" : "DISABLED";
    const version = current + 1;
    setMutating(true);
    setStepUpProofId("");
    setFeedback(null);
    setError(null);
    try {
      const change = publish ? publishRuleVersion : disableRuleVersion;
      const { result } = pinned
        ? await signAndSend(publish ? "CR-09.rule.publish.v1" : "CR-09.rule.disable.v1", current, proofId)
        : await change(activeTenantId, {
        ruleId, ruleVersion: current, expectedVersion: current, stepUpProofId: proofId, resourceId,
      });
      const read = await loadWorkspace({
        resourceId, preferredRuleId: ruleId, syncDraftFromServer: true, silent: true,
      });
      const updated = read?.rules.find(r => r.rule_id === ruleId && r.resource_id === resourceId);
      const snapshot = updated?.versions.find(v => v.version === version);
      const expected = { ...saved.spec, version, enabled: publish ? saved.spec.enabled : false };
      if (result.rule_id !== ruleId || result.version !== version || result.state !== state ||
          result.evaluation !== "NOT_EVALUATED" || updated?.current_version !== version ||
          updated.latest_state !== state || snapshot?.state !== state || !sameDraft(snapshot.spec, expected) ||
          (publish ? updated.published_version !== version : pinned && updated.published_version != null)) {
        setError(locale === "ru" ? "Изменение не подтверждено. Обновите список правил."
          : "Change not confirmed. Refresh the rule list.");
        return;
      }
      setFeedback(`${publish ? copy.feedback.publishedPrefix : copy.feedback.disabledPrefix} v${version}`);
      announce(publish ? copy.announcements.published : copy.announcements.disabled);
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId, preferredRuleId: ruleId, syncDraftFromServer: true, silent: true });
      }
      setError(publish ? mapPublicationError(err) : mapActionError(err));
    } finally {
      setMutating(false);
    }
  };

  const handleRollback = async (targetVersion: number, proofId: string) => {
    const source = activeRule?.versions.find(v => v.version === targetVersion && v.state === "PUBLISHED");
    if (isOffline || mutating || !rollbackReady || !activeRule || !source || !proofId ||
        proofId !== stepUpProofId.trim() || targetVersion >= activeRule.current_version ||
        (pinned && !rollbackTargets.includes(source))) {
      return;
    }
    setMutating(true);
    setStepUpProofId("");
    setFeedback(null);
    setError(null);
    try {
      const version = activeRule.current_version + 1;
      const { result } = pinned
        ? await signAndSend("CR-09.rule.rollback.v1", targetVersion, proofId)
        : await rollbackRuleVersion(activeTenantId, {
        ruleId: activeRule.rule_id, targetVersion, expectedVersion: activeRule.current_version,
        stepUpProofId: proofId, resourceId: activeRule.resource_id,
      });
      const read = await loadWorkspace({
        resourceId: activeResourceId, preferredRuleId: activeRule.rule_id,
        syncDraftFromServer: true, silent: true,
      });
      const updated = read?.rules.find(r => r.rule_id === activeRule.rule_id && r.resource_id === activeResourceId);
      const snapshot = updated?.versions.find(v => v.version === version);
      if (result.rule_id !== activeRule.rule_id || result.version !== version || result.state !== "PUBLISHED" ||
          result.evaluation !== "NOT_EVALUATED" || updated?.current_version !== version ||
          updated.published_version !== version || updated.latest_state !== "PUBLISHED" ||
          snapshot?.state !== "PUBLISHED" || snapshot.rolled_back_from_version !== targetVersion ||
          !sameDraft(snapshot.spec, { ...source.spec, version }) ||
          !activeRule.versions.every(old => updated.versions.some(v => v.version === old.version &&
            v.state === old.state && sameDraft(v.spec, old.spec)))) {
        setError(locale === "ru" ? "Возврат версии не подтверждён. Обновите правила."
          : "Rollback unconfirmed. Refresh the rules.");
        return;
      }
      setPreviewVersion(null);
      setPreviewOutcome(null);
      setFeedback(`${copy.feedback.rolledBackPrefix} v${version}`);
      announce(copy.announcements.rolledBack);
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({
          resourceId: activeResourceId,
          preferredRuleId: activeRule.rule_id,
          syncDraftFromServer: true,
          silent: true,
        });
      }
      setError(mapPublicationError(err));
    } finally {
      setMutating(false);
    }
  };

  const prepared = useMemo(() => {
    if (localOnly || !pinned || !projection || phase !== "READY" || !canDraft ||
        selectedRuleId !== NEW_RULE_SENTINEL) return [];
    return drafts.flatMap((draft, index) => {
      const spec = prepareRuleForGroup(draft, activeTenantId, pinned, projection);
      return spec ? [{ spec, number: index + 1 }] : [];
    });
  }, [localOnly, pinned, projection, phase, canDraft, selectedRuleId, drafts, activeTenantId]);

  // Only a new, unbound draft for this same tenant can be attached explicitly.
  const local = !localOnly && pinned && canDraft && !isOffline && selectedRuleId === NEW_RULE_SENTINEL &&
    editorMode === "ADVANCED" && !candidate ? parseAdvancedJsonToSpec(advancedJsonText, "") : null;
  const importable = pinned && projection && local?.ok && local.spec.version === 1 &&
    !projection.rules.some(rule => rule.rule_id === local.spec.ruleId)
    ? { ...local.spec, resourceId: pinned } : null;

  const editor = editorMode === "SIMPLE" ? (
      <RuleSimpleEditorPanel
        step={pinned && !localOnly ? step : undefined}
        locale={locale}
        draftSpec={draftSpec}
        canDraft={localOnly || (canDraft && !isOffline)}
        busy={mutating}
        isComplexPredicate={isComplexPredicate}
        onChangeSpec={handleSimpleSpecChange}
      />
    ) : (
      <RuleAdvancedEditorPanel
        locale={locale}
        jsonText={advancedJsonText}
        spec={correctId ? candidate : null}
        onReset={() => handleAdvancedTextChange(JSON.stringify(draftSpec, null, 2))}
        parseError={importable ? null : advancedJsonError ?? (parsedDraft && !parsedDraft.ok ? parsedDraft.message :
          !correctId ? copy.errors.invalidRuleShape : null)}
        canDraft={localOnly || (canDraft && !isOffline)}
        busy={mutating}
        onChangeJsonText={handleAdvancedTextChange}
        onFormatJson={handleFormatJson}
        onApplyJson={handleApplyJson}
      />
    );

  if (localOnly) {
    const t = (ru: string, en: string) => locale === "ru" ? ru : en;
    const selected = drafts.find(d => d.ruleId === candidate?.ruleId.trim());
    const ready = valid && candidate?.version === 1;
    function open(spec: RuleSpec) {
      handleSimpleSpecChange(cloneRuleSpec(spec));
      setEditorMode(computeIsComplexPredicate(spec) ? "ADVANCED" : "SIMPLE");
    }
    return <section className="rules-workspace stack-md" data-testid="local-rule-preparation"
      style={{ minWidth: 0, overflowWrap: "anywhere" }}>
      <h3>{t("Локальные черновики", "Local drafts")}</h3>
      <p>{t("Добавьте черновик в список, чтобы вернуться к нему в этом сеансе. При закрытии приложения или смене сеанса список очистится.",
        "Add a draft to the list to return to it during this session. Closing the app or changing sessions clears the list.")}</p>
      {drafts.length > 0 && <ul>{drafts.map((d, index) => <li key={d.ruleId}>
        <button type="button" data-testid="prepared-rule-open" onClick={() => open(d)} title={d.ruleId}>
          {t("Черновик", "Draft")} {index + 1} · {t("приоритет", "priority")} {d.priority}
        </button>
        <button type="button" onClick={() => {
          setFeedback(null);
          setDrafts(list => list.filter(item => item !== d));
        }}>
          {t("Убрать из списка", "Remove from list")}</button>
      </li>)}</ul>}
      <button type="button" onClick={() => open(makeDefaultDraftSpec(activeTenantId, ""))}>
        {t("Новый черновик", "New draft")}</button>
      <details open={editorMode === "ADVANCED"}>
        <summary>{t("Дополнительно · JSON", "Advanced · JSON")}</summary>
      <div className="row-wrap" role="group" aria-label={copy.editorModeLabel}>
        <button type="button" aria-pressed={editorMode === "SIMPLE"} onClick={handleSwitchToSimple}>{copy.modeSimpleBtn}</button>
        <button type="button" aria-pressed={editorMode === "ADVANCED"} onClick={handleSwitchToAdvanced}>{copy.modeAdvancedBtn}</button>
      </div>
      </details>
      {editor}
      {ready && candidate && <RuleSentence spec={candidate} locale={locale} />}
      <p role="status">{ready ? t("Структура проверена на устройстве. Сервер не оценивал правило.",
        "Structure checked on this device. The server has not evaluated the rule.")
        : t("Проверьте структуру, условия и действия. Для нового правила нужна версия 1.",
          "Check the structure, conditions and actions. A new rule requires version 1.")}</p>
      <button type="button" data-testid="prepared-rule-save" disabled={!ready} onClick={() => {
        if (!ready || !candidate) return;
        const item = cloneRuleSpec({ ...candidate, ruleId: candidate.ruleId.trim() });
        setDrafts(list => list.some(d => d.ruleId === item.ruleId)
          ? list.map(d => d.ruleId === item.ruleId ? item : d) : [...list, item]);
        setFeedback(t("Черновик в списке этого сеанса.", "Draft saved for this session."));
      }}>{selected ? t("Обновить локальный черновик", "Update local draft")
        : t("Добавить в локальный список", "Add to local list")}</button>
      {feedback && <p role="status">{feedback}</p>}
      <h3>{t("После подключения группы", "After connecting the group")}</h3>
      <p>{t("Откройте правила группы → новое правило → локальные заготовки. Выберите заготовку и сохраните черновик в группе. Затем выберите событие для предпросмотра.",
        "Open the group’s rules → new rule → local drafts. Choose a draft, save it in the group, then select a preview event.")}</p>
      <h3>{t("Публикация", "Publication")}</h3>
      <p>{t("Здесь публикация недоступна. В подключённой группе она требует отдельного разрешения и подтверждения.",
        "Publishing is unavailable here. It requires separate permission and confirmation in the connected group.")}</p>
    </section>;
  }

  const editing = !!pinned && step >= 0;
  const checking = !pinned || step === 4;
  const secondary = editing && checking && section !== "check";
  const titles: Record<RuleSection, string> = ru ? {
    check: "Проверка", history: "История версий и срабатываний", manage: "Управление версиями",
    manual: "Ручная проверка", diagnostics: "Диагностика",
  } : {
    check: "Review", history: "Versions and matches", manage: "Manage versions",
    manual: "Manual review", diagnostics: "Diagnostics",
  };
  function returnToCheck() {
    if (mutating) return;
    if (section === "manage") {
      generation.current++;
      pending.current = null;
      setStepUpProofId("");
      setFeedback(null);
      setError(null);
    }
    setSection("check");
  }
  const stages = ru ? ["Где", "Событие", "Условия", "Действие", "Проверка"] :
    ["Where", "Event", "Conditions", "Action", "Review"];
  function openRule(id: string) {
    if (id !== selectedRuleId) {
      if (edited.current && !savedMatches && !window.confirm(ru ? "Открыть другое правило и заменить несохранённые изменения?" : "Discard changes and open another rule?")) return;
      edited.current = false;
      handleSelectRule(id);
      setEditorMode("SIMPLE");
    }
    setSection("check");
    move(id === NEW_RULE_SENTINEL ? 0 : 4);
  }
  return (
    <section
      className="rules-workspace stack-md"
      data-testid="rules-view" data-r4-level={secondary ? "rule-" + section : editing ? "rule-" + step : undefined}
      aria-label={copy.title}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* Header */}
      {secondary && <>
        <button type="button" className="r4-back btn btn-secondary" data-r4-back data-testid="rule-return-check"
          disabled={mutating} onClick={returnToCheck}>
          {section === "manage" ? (ru ? "Отмена · к проверке" : "Cancel · back to review")
            : (ru ? "← К проверке" : "← Back to review")}
        </button>
        <h2>{titles[section]}</h2>
        {activeRule && projection && <div className="r4-card stack-xs" data-testid="rule-context">
          <strong>{ru ? "Правило" : "Rule"} · {ruleName(activeRule.rule_id, projection.rules.indexOf(activeRule))}</strong>
          <span>{ru ? "Группа" : "Group"} · {props.executor?.group ?? projection.resources[0]?.name ?? pinned}</span>
          <span>{ru ? "Текущая версия" : "Current version"} · v{activeRule.current_version}</span>
          {section === "manage" && <span>{ru ? "Опубликовано" : "Published"} · {activeRule.published_version == null
            ? (ru ? "нет" : "none") : "v" + activeRule.published_version}</span>}
        </div>}
      </>}
      {editing && !secondary && <>
        <button type="button" className="r4-back btn btn-secondary" data-r4-back disabled={mutating}
          onClick={() => move(step === 0 || step === 4 && activeRule ? -1 : step - 1)}>
          {step === 0 || step === 4 && activeRule ? (ru ? "← К правилам" : "← Rules") : (ru ? "← Назад" : "← Back")}
        </button>
        <h2>{stages[step]} · {step + 1}/{stages.length}</h2>
        <progress aria-label={stages[step]} max={stages.length} value={step + 1} />
        <small>{ru ? "Событие → Условия → Действие → Результат" : "Event → Conditions → Action → Result"}</small>
        <div className="r4-tabs row-wrap">
          {stages.map((title, index) => <button className="btn btn-secondary" type="button" key={title}
            data-testid={"rule-step-" + index} disabled={mutating} aria-pressed={step === index}
            onClick={() => move(index)}>{title}</button>)}
        </div>
        <strong>{props.executor?.group ?? projection?.resources[0]?.name}
          {props.executor && " · " + (ru ? "Бот " : "Bot ") + props.executor.bot}</strong>
        {step === 0 && <p>{ru ? "Правило действует только в выбранной группе. Для выбора другой вернитесь к списку." :
          "This rule applies only to this group. Return to the list to select another."}</p>}
      </>}
      {!editing && <>
      <header
        className="card rules-card stack-sm"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="row-between row-wrap" style={{ gap: "10px", minWidth: 0 }}>
          {!pinned && <>
          <div className="stack-xs" style={{ minWidth: 0 }}>
            <h1 style={{ margin: 0, fontSize: "1.25rem", overflowWrap: "anywhere" }}>
              {copy.title}
            </h1>
            <p className="text-sm text-muted" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>

          </>}
          <div className="row-wrap" style={{ gap: "8px" }}>
            {onGoModeration && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="rules-go-moderation-btn"
                onClick={onGoModeration}
                style={{ minHeight: "44px" }}
              >
                {pinned ? (ru ? "Модерация проекта" : "Project moderation") : copy.goModerationBtn}
              </button>
            )}
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="rules-refresh-btn"
              disabled={phase === "LOADING" || mutating}
              onClick={() => {
                void loadWorkspace({
                  resourceId: activeResourceId,
                  preferredRuleId: selectedRuleId || undefined,
                  syncDraftFromServer: !edited.current,
                });
              }}
              style={{ minHeight: "44px" }}
            >
              {copy.refreshBtn}
            </button>
          </div>
        </div>

        {/* Resource + Rule selectors & Mode Switcher */}
        {projection && (
          <div className="stack-sm" style={{ minWidth: 0 }}>
            {!pinned && <>
            <div
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(auto-fit, minmax(min(220px, 100%), 1fr))",
                gap: "12px",
                minWidth: 0,
              }}
            >
              {pinned && projection.resources[0] ? (
                <div className="stack-xs" data-testid="rule-group" style={{ overflowWrap: "anywhere" }}>
                  <strong>{locale === "ru" ? "Выбранная группа" : "Selected group"} · {projection.resources[0].name}</strong>
                  <small>{locale === "ru" ? "Перед сменой группы сохраните черновик."
                    : "Save your draft before switching groups."}</small>
                </div>
              ) : projection.resources.length > 0 && (
                <div className="stack-xs" style={{ minWidth: 0 }}>
                  <label className="field-label" htmlFor="rules-resource-select">
                    {copy.resourceLabel}
                  </label>
                  <select
                    id="rules-resource-select"
                    className="field-select"
                    data-testid="rules-resource-select"
                    value={activeResourceId}
                    disabled={mutating}
                    onChange={(e) => handleSelectResource(e.target.value)}
                    style={{
                      width: "100%",
                      maxWidth: "100%",
                      minHeight: "44px",
                      boxSizing: "border-box",
                    }}
                  >
                    {projection.resources.map((res) => (
                      <option key={res.resource_id} value={res.resource_id}>
                        {res.name} ({res.resource_type})
                      </option>
                    ))}
                  </select>
                </div>
              )}

              <div className="stack-xs" style={{ minWidth: 0 }}>
                <label className="field-label" htmlFor="rules-select">
                  {copy.ruleSelectLabel}
                </label>
                <select
                  id="rules-select"
                  className="field-select"
                  data-testid="rules-select"
                  value={selectedRuleId || NEW_RULE_SENTINEL}
                  disabled={mutating}
                  onChange={(e) => handleSelectRule(e.target.value)}
                  style={{
                    width: "100%",
                    maxWidth: "100%",
                    minHeight: "44px",
                    boxSizing: "border-box",
                  }}
                >
                  {projection.rules.map((r, index) => (
                    <option key={r.rule_id} value={r.rule_id}>
                      {ruleName(r.rule_id, index)} (v{r.current_version} ·{" "}
                      {formatRuleStateLabel(r.latest_state, copy)})
                    </option>
                  ))}
                  <option value={NEW_RULE_SENTINEL}>{copy.newRuleOption}</option>
                </select>
              </div>
            </div>

            </>}
            {pinned && <section className="stack-xs" data-testid="group-rule-list">
              {canDraft && <button type="button" className="btn btn-primary r4-primary touch-target" disabled={mutating || isOffline}
                onClick={() => openRule(NEW_RULE_SENTINEL)}>{ru ? "Создать правило" : "Create rule"}</button>}
              <h3>{locale === "ru" ? "Правила группы" : "Group rules"} · {projection.rules.length}</h3>
              {!projection.rules.length && <p>{locale === "ru" ? "В группе пока нет правил." : "No rules in this group yet."}</p>}
              {projection.rules.map((rule, index) => {
                const current = rule.versions.find(v => v.version === rule.current_version);
                return <button type="button" className="btn touch-target" key={rule.rule_id}
                  data-testid="group-rule-row" disabled={mutating} aria-pressed={selectedRuleId === rule.rule_id}
                  style={{ textAlign: "start", whiteSpace: "normal", overflowWrap: "anywhere" }}
                  onClick={() => openRule(rule.rule_id)}>
                  <strong>{ruleName(rule.rule_id, index)}</strong>
                  <span>{formatRuleStateLabel(rule.latest_state, copy)} · v{rule.current_version}</span>
                  {" · "}{current?.spec.trigger === "MESSAGE" ? (locale === "ru" ? "Сообщение" : "Message")
                    : current?.spec.trigger === "JOIN_OBSERVED" ? (locale === "ru" ? "Вступление" : "Join")
                    : current?.spec.trigger === "MODERATION_FACT" ? (locale === "ru" ? "Модерация" : "Moderation")
                    : current?.spec.trigger} · {locale === "ru" ? "Приоритет" : "Priority"} {current?.spec.priority ?? "—"}
                  {rule.published_version != null && (locale === "ru" ? " · Опубликована v" : " · Published v") + rule.published_version}
                </button>;
              })}
            </section>}

          </div>
        )}
      </header>
      </>}

      {/* Offline limited banner */}
      {isOffline && (
        <OfflineLimitedBanner
          scopeLabel={activeResourceId}
          onRetry={() => {
            void loadWorkspace({
              resourceId: activeResourceId,
              preferredRuleId: selectedRuleId || undefined,
              syncDraftFromServer: false,
            });
          }}
          testId="rules-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error states */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.loadingMessage}
          testId="rules-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && pinned && (
        <div role="alert" className="at-box">
          <strong>{locale === "ru" ? "Правила группы недоступны" : "Group rules unavailable"}</strong>
          <p>{locale === "ru" ? "Откройте проект → «Повторно проверить права», затем вернитесь к правилам. Если это не помогло, уточните у владельца проекта, есть ли у вас доступ к правилам."
            : "Check bot permissions in project settings and your access to rules."}</p>
        </div>
      )}
      {phase === "FORBIDDEN" && !pinned && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.forbiddenTitle}
          detail={copy.forbiddenBody}
          correlationId={loadError?.correlation_id ?? null}
          retryable={false}
          testId="rules-forbidden-state"
        />
      )}

      {phase === "ERROR" && (
        <ErrorState
          code={loadError?.code ?? "INVALID_REQUEST"}
          correlationId={loadError?.correlation_id ?? null}
          retryable={loadError?.retryable ?? true}
          onRetry={() => {
            void loadWorkspace({
              resourceId: activeResourceId,
              syncDraftFromServer: true,
            });
          }}
          testId="rules-error-state"
        />
      )}

      {/* Feedback & error banners */}
      {feedback && (
        <div
          className="card state-panel state-panel--ok"
          data-testid="rules-feedback"
          role="status"
          aria-live="polite"
          style={{
            minWidth: 0,
            boxSizing: "border-box",
            border: "1px solid var(--success, #15803D)",
          }}
        >
          <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
            {feedback}
          </p>
        </div>
      )}

      {error && (
        <div
          className="card state-panel state-panel--danger"
          ref={errorPanel}
          data-testid="rules-error"
          role="alert"
          aria-live="assertive"
          style={{
            minWidth: 0,
            boxSizing: "border-box",
            border: "1px solid var(--danger, #B91C1C)",
          }}
        >
          <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
            {error}
          </p>
        </div>
      )}

      {/* Main Editor + Preview/History Grid */}
      {(!pinned || editing) && (phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) &&
        projection !== null && (
          <div className="stack-md" style={{ minWidth: 0, maxWidth: "100%" }}>
            {!canDraft && (
              <div
                className="card card-subtle"
                data-testid="rules-readonly-notice"
                role="status"
                style={{ minWidth: 0, boxSizing: "border-box" }}
              >
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.readOnlyNotice}
                </p>
              </div>
            )}

            <div className="stack-sm">
              <div className="stack-sm" hidden={!!pinned && step !== 0}>
                <PreparedRulePicker locale={locale} drafts={prepared} disabled={mutating}
                  onPick={spec => {
                    handleSimpleSpecChange(spec);
                    setEditorMode(computeIsComplexPredicate(spec) ? "ADVANCED" : "SIMPLE");
                    setError(null);
                    setFeedback(locale === "ru"
                      ? "Заготовка открыта. Проверьте условия и сохраните черновик в группе."
                      : "Draft loaded. Check the conditions and save the draft in this group.");
                  }} />
              </div>
              {(!pinned || step > 0 && step < 4) && <>
                {editorMode === "SIMPLE" && editor}
                <details open={editorMode === "ADVANCED"}>
                  <summary>{ru ? "Дополнительно · JSON" : "Advanced · JSON"}</summary>
              <div
                className="row-wrap"
                role="group"
                aria-label={copy.editorModeLabel}
                style={{ gap: "8px", minWidth: 0 }}
              >
                <button
                  type="button"
                  className={
                    editorMode === "SIMPLE"
                      ? "btn btn-primary touch-target"
                      : "btn btn-secondary touch-target"
                  }
                  data-testid="editor-mode-simple-btn"
                  aria-pressed={editorMode === "SIMPLE"}
                  onClick={handleSwitchToSimple}
                  style={{ minHeight: "44px" }}
                >
                  {copy.modeSimpleBtn}
                </button>
                <button
                  type="button"
                  className={
                    editorMode === "ADVANCED"
                      ? "btn btn-primary touch-target"
                      : "btn btn-secondary touch-target"
                  }
                  data-testid="editor-mode-advanced-btn"
                  aria-pressed={editorMode === "ADVANCED"}
                  onClick={handleSwitchToAdvanced}
                  style={{ minHeight: "44px" }}
                >
                  {copy.modeAdvancedBtn}
                </button>
              </div>
                  {editorMode === "ADVANCED" && editor}
                </details>
              </>}
              {editing && step < 4 && <button className="btn btn-primary r4-primary" type="button"
                data-testid="rule-next" disabled={mutating} onClick={() => move(step + 1)}>
                {ru ? "Далее" : "Next"} → {stages[step + 1]}</button>}
              {checking && <div className="stack-sm">
                {!secondary && <>
                {valid && candidate && <RuleSentence spec={candidate} locale={locale}
                  group={projection.resources.find(r => r.resource_id === activeResourceId)?.name} />}
                {importable && <button type="button" className="btn btn-secondary"
                  disabled={mutating} onClick={() => handleSimpleSpecChange(importable)}>
                  {locale === "ru" ? "Подставить выбранную группу в локальный черновик"
                    : "Use the selected group in this local draft"}
                </button>}
                <p role="status" data-testid="rule-validation">
                  {importable ? (locale === "ru" ? "Сначала подставьте выбранную группу в черновик."
                    : "Attach the selected group to the draft first.")
                    : !correctId ? (locale === "ru" ? "Выберите правило из списка для изменения или задайте новый ID при создании."
                    : "Select a rule to edit it or use a new ID when creating a rule.")
                    : !valid ? (parsedDraft && !parsedDraft.ok ? parsedDraft.message : locale === "ru"
                      ? "Заполните условия и проверьте выбранное действие перед сохранением."
                      : "Complete the conditions and check the action before saving.")
                    : !savedMatches ? (locale === "ru"
                      ? "Структура проверена. Сохраните черновик для проверки на сервере и предпросмотра."
                      : "Structure checked. Save the draft for server validation and preview.")
                    : !canPreview ? (locale === "ru" ? "Нет права на предпросмотр." : "Preview permission required.")
                    : !selectedSampleIds.length ? (locale === "ru" ? "Выберите тестовое событие." : "Select a sample event.")
                    : (locale === "ru" ? "Предпросмотр сохранённой версии " : "Preview saved version ") + previewTarget?.version}
                </p>
                {canDraft && !savedMatches && (
                  <button
                    type="button"
                    className="btn btn-primary touch-target"
                    data-testid="rule-draft-save-btn"
                    disabled={mutating || isOffline || !valid}
                    onClick={() => {
                      void handleSaveDraft();
                    }}
                    style={{ minHeight: "44px" }}
                  >
                    {mutating ? copy.savingDraftBtn : copy.saveDraftBtn}
                  </button>
                )}
                {pinned && activeRule && <p className="text-xs" data-testid="rule-published-version">
                  {locale === "ru" ? "Опубликованная версия " : "Published version "}
                  {activeRule.published_version == null ? "—" : "v" + activeRule.published_version}
                  {canDraft && (locale === "ru"
                    ? ". Сохранение изменений создаёт черновик. Публикацию нужно подтвердить на устройстве."
                    : ". Saving changes creates a draft. Confirm publication on your device.")}
                </p>}
                </>}
                {manualReady && pinned && activeRule && saved && (
                  <div hidden={section !== "manual"}>
                  <ManualGroupReview
                    key={JSON.stringify([session.sessionKey, props.subjectId, activeTenantId, pinned, activeRule.rule_id, saved.version])}
                    target={{ project_id: activeTenantId, resource_id: pinned, rule_id: activeRule.rule_id, rule_version: saved.version }}
                    ru={ru} disabled={mutating} />
                  </div>
                )}
                {section === "diagnostics" && warningReady && saved && <section className="r4-card stack-sm">
                  <h3>{ru ? "Очередь Telegram" : "Telegram queue"}</h3>
                  <p>{ru ? "Если разрешено, бот может отправить реальное предупреждение или ответить на команду из очереди."
                    : "If permitted, the bot may send a real warning or reply to a queued command."}</p>
                  <button type="button" className="btn btn-primary touch-target" disabled={mutating}
                    data-testid="poll-published-warning" onClick={pollPublishedWarning}>
                    {ru ? "Обработать следующее обновление (1)" : "Process the next update"} · v{saved.version}
                  </button>
                  {pollStatus && <p role="status">{pollMessage(pollStatus)}</p>}
                </section>}
                {(!pinned || (activeRule && section !== "manual" && (secondary || savedMatches))) && <RulePreviewAndHistoryPanel
                  key={pinned ? section : "all"}
                  section={pinned ? section : undefined}
                  locale={locale}
                  activeRule={activeRule}
                  draftVersion={previewTarget?.version ?? draftSpec.version}
                  onPreviewVersion={version => {
                    setPreviewVersion(version);
                    setPreviewOutcome(null);
                    setFeedback(null);
                  }}
                  sampleEvents={projection.sample_events}
                  selectedSampleIds={selectedSampleIds}
                  previewOutcome={savedMatches ? previewOutcome : null}
                  durableQuotaUsed={projection.durable_quota_used}
                  effectsEmittedCount={projection.effects_emitted_count}
                  auditLog={pinned ? projection.audit_log.filter(item => item.rule_id === activeRule?.rule_id)
                    : projection.audit_log}
                  canPreview={previewReady}
                  personal={!!pinned}
                  canPublish={publishReady && !isOffline}
                  canRollback={rollbackReady && !isOffline}
                  rollbackTargets={pinned ? rollbackTargets : undefined}
                  onCorrect={pinned && canDraft && !isOffline && savedMatches && saved?.spec.enabled &&
                    saved.spec.trigger === "MODERATION_FACT" ? kind => {
                      if (mutating || !activeRule?.matches?.some(item => item.fact_kind === kind)) return;
                      const next = cloneRuleSpec(saved.spec);
                      next.predicate = { op: "all", args: [next.predicate,
                        { op: "not", arg: { op: "eq", field: "fact.kind", value: kind } }] };
                      if (!validDraft(next)) {
                        setError(locale === "ru" ? "Исключение превышает лимиты правила." : "Exception exceeds rule limits.");
                        return;
                      }
                      setStepUpProofId("");
                      setPreviewVersion(null);
                      setEditorMode(computeIsComplexPredicate(next) ? "ADVANCED" : "SIMPLE");
                      setSection("check");
                      move(2);
                      handleSimpleSpecChange(next);
                      setFeedback(locale === "ru" ? "Исключение подготовлено. Проверьте и сохраните черновик."
                        : "Exception prepared. Review and save the draft.");
                    } : undefined}
                  canDisable={disableReady && !isOffline}
                  busy={mutating}
                  stepUpProofId={stepUpProofId}
                  onChangeStepUpProofId={setStepUpProofId}
                  onMintStepUpProof={handleMintStepUpProof}
                  onToggleSampleId={handleToggleSampleId}
                  onRunPreview={handleRunPreview}
                  onPublish={id => changeLifecycle(true, id)}
                  onRollback={handleRollback}
                  onDisable={id => changeLifecycle(false, id)}
                />}
                {pinned && activeRule && !secondary && <div role="group" className="stack-xs" style={{display:"grid",gridTemplateColumns:"minmax(0,1fr)",gap:8}} aria-label={ru ? "Действия с правилом" : "Rule tools"}>
                  {(["history", "manage", "manual", "diagnostics"] as const).map(tool => {
                    if (tool === "manual" && !manualReady) return null;
                    if (tool === "manage" && (isOffline || !(publishReady || disableReady || rollbackReady))) return null;
                    return <button key={tool} type="button" className="btn btn-secondary r4-secondary"
                      data-testid={"rule-open-" + tool} disabled={mutating} onClick={() => setSection(tool)}>
                      {titles[tool]} →
                    </button>;
                  })}
                </div>}
              </div>}
            </div>
          </div>
        )}
    </section>
  );
}

export default RulesView;

type ManualEvent = { event: string; at: number; reviewed: boolean };
type ManualStatus = "MATCH" | "NO_MATCH" | "ALREADY_REVIEWED" | "NOT_FOUND" | "HISTORY";
type ManualCommand =
  | { op: "review_group_message"; chat_id: string; message_id: number }
  | { op: "group_review_history" }
  | { op: "mark_group_reviewed"; event: string };

function ManualGroupReview({ target, ru, disabled }: {
  target: { project_id: string; resource_id: string; rule_id: string; rule_version: number };
  ru: boolean;
  disabled: boolean;
}) {
  const [link, setLink] = useState("");
  const [history, setHistory] = useState<ManualEvent[]>();
  const [status, setStatus] = useState<ManualStatus | "FORBIDDEN" | "ERROR" | "BUSY">();
  const pending = useRef<AbortController | null>(null);
  useLayoutEffect(() => () => pending.current?.abort(), []);
  const busy = disabled || status === "BUSY";
  const match = /^(?:https:\/\/)?t\.me\/c\/([1-9]\d*)\/([1-9]\d*)$/.exec(link.trim());
  const message = match && Number.isSafeInteger(Number(match[2])) &&
    Number.isSafeInteger(Number("-100" + match[1]))
    ? { chat_id: "-100" + match[1], message_id: Number(match[2]) } : null;

  async function run(command: ManualCommand) {
    if (busy || pending.current) return;
    const controller = new AbortController();
    pending.current = controller;
    const { signal } = controller;
    setStatus("BUSY");
    try {
      const result = await ftRequest<{ status: ManualStatus; history: ManualEvent[] }>(
        "commands", { ...target, ...command }, signal);
      if (signal.aborted) return;
      if ((command.op === "review_group_message"
        ? !["MATCH", "NO_MATCH", "ALREADY_REVIEWED", "NOT_FOUND"].includes(result.status)
        : result.status !== "HISTORY") ||
        !Array.isArray(result.history) || !result.history.every(row =>
          typeof row.event === "string" && row.event.trim() && typeof row.reviewed === "boolean" &&
          Number.isSafeInteger(row.at) && row.at >= 0 && row.at <= 8640000000000)) throw Error();
      setHistory(result.history);
      setStatus(result.status);
      if (command.op === "review_group_message") setLink("");
    } catch (err) {
      if (!signal.aborted) {
        setHistory(undefined);
        setStatus(err instanceof Error && err.message === "403" ? "FORBIDDEN" : "ERROR");
      }
    } finally {
      pending.current = null;
    }
  }

  const reviewed = ru ? "Рассмотрено" : "Reviewed";
  const feedback = status && {
    MATCH: ru ? "Есть совпадение." : "Rule matched.",
    NO_MATCH: ru ? "Нет совпадения." : "No match.",
    ALREADY_REVIEWED: ru ? "Уже рассмотрено." : "Already reviewed.",
    NOT_FOUND: ru ? "Сообщение не найдено." : "Message not found.",
    HISTORY: "",
    FORBIDDEN: groupAccessHint(ru),
    ERROR: ru ? "Проверка недоступна." : "Review unavailable.",
    BUSY: ru ? "Загрузка…" : "Loading…",
  }[status];
  return (
    <section className="card-subtle stack-xs">
      <h3>{ru ? "Ручная проверка" : "Manual review"} · v{target.rule_version}</h3>
      <p>{ru ? "Только для своей тестовой группы. Сообщения не отправляются, санкции не применяются."
        : "For your own test group only. No messages are sent or sanctions applied."}</p>
      <label>{ru ? "Приватная ссылка на сообщение" : "Private message link"}
        <input value={link} autoComplete="off" spellCheck={false} disabled={busy}
          placeholder="https://t.me/c/1234567890/42"
          onChange={e => { setLink(e.target.value); setStatus(undefined); }} />
      </label>
      {link && !message && <p>{ru ? "Нужна ссылка вида t.me/c/123/42" : "Use a link like t.me/c/123/42"}</p>}
      <button type="button" className="btn btn-primary touch-target" disabled={busy || !message}
        onClick={() => message && void run({ op: "review_group_message", ...message })}>
        {ru ? "Проверить сообщение" : "Check message"}
      </button>
      <p role="status">{feedback}</p>
      <h4>{ru ? "История ручных проверок" : "Manual review history"}</h4>
      <button type="button" disabled={busy} onClick={() => void run({ op: "group_review_history" })}>
        {ru ? "Загрузить историю" : "Load history"}
      </button>
      {history?.length === 0 && <p>{ru ? "Проверок пока нет." : "No checks yet."}</p>}
      {history && <ul>{history.map(row => (
        <li key={row.event}>
          {new Date(row.at * 1000).toLocaleString(ru ? "ru-RU" : "en-GB")} · {row.reviewed ? reviewed :
            <button type="button" disabled={busy}
              onClick={() => void run({ op: "mark_group_reviewed", event: row.event })}>{reviewed}</button>}
        </li>
      ))}</ul>}
    </section>
  );
}
