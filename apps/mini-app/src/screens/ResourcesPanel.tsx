import { useSession } from "../state/sessionContext";
import { ProjectResources } from "./ResourceObservations";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { isApiError } from "../api/client";
import {
  readResources,
  registerResource,
  updateResource,
  verifyResourceControl,
} from "../api/management";
import type {
  ApiError,
  ManagedResourceItem,
  ResourceControlVerifyResult,
} from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { EmptyState, ErrorState, LoadingState } from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { StepUpPanel, type StepUpReadyPayload } from "../components/StepUpPanel";
import { useI18n, type Locale } from "../i18n";

export interface ResourcesPanelProps {
  readonly tenantId: string;
  readonly communityId: string;
  readonly onResourcesChanged?: () => Promise<void> | void;
}

type ResourceStepUpCommandId =
  | "CR-01.resource.register.v1"
  | "CR-01.resource.control.verify.v1"
  | "CR-01.resource.update.v1";

interface BoundStepUpProof {
  readonly proofId: string;
  readonly commandId: ResourceStepUpCommandId;
  readonly targetId: string | null;
}

interface ResourcesCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly boundaryNotice: string;
  readonly guardDisclaimer: string;
  readonly refreshBtn: string;
  readonly registerSectionTitle: string;
  readonly nameLabel: string;
  readonly namePlaceholder: string;
  readonly typeLabel: string;
  readonly typeGroup: string;
  readonly typeChannel: string;
  readonly chatIdLabel: string;
  readonly chatIdPlaceholder: string;
  readonly chatIdHint: string;
  readonly stepUpRequiredHint: string;
  readonly stepUpActiveHint: string;
  readonly stepUpActionLabel: string;
  readonly stepUpActionRegister: string;
  readonly stepUpActionVerify: string;
  readonly stepUpActionUpdate: string;
  readonly stepUpTargetLabel: string;
  readonly stepUpNoTargetsOption: string;
  readonly stepUpActiveBoundPrefix: string;
  readonly registerBtn: string;
  readonly registeringBtn: string;
  readonly listSectionTitle: string;
  readonly emptyTitle: string;
  readonly emptyMessage: string;
  readonly resourceIdLabel: string;
  readonly typeKindLabel: string;
  readonly roleLabel: string;
  readonly chatFieldLabel: string;
  readonly chatNotSet: string;
  readonly versionLabel: string;
  readonly evidenceLabel: string;
  readonly reasonCodeLabel: string;
  readonly observedAtLabel: string;
  readonly neverObserved: string;
  readonly botRightsHeading: string;
  readonly botRightsHint: string;
  readonly rightAdmin: string;
  readonly rightInvite: string;
  readonly rightRestrict: string;
  readonly rightDelete: string;
  readonly rightPost: string;
  readonly triTrue: string;
  readonly triFalse: string;
  readonly triUnknown: string;
  readonly guardCapabilityLabel: string;
  readonly guardAssignmentLabel: string;
  readonly verifySectionLabel: string;
  readonly verifyChatPlaceholder: string;
  readonly verifyBtn: string;
  readonly verifyingBtn: string;
  readonly renameSectionLabel: string;
  readonly renamePlaceholder: string;
  readonly updateBtn: string;
  readonly updatingBtn: string;
  readonly registerSuccess: string;
  readonly verifySuccessPrefix: string;
  readonly updateSuccess: string;
  readonly versionConflictHint: string;
  readonly missingChatError: string;
  readonly missingNameError: string;
  readonly stateLabels: Record<string, string>;
  readonly guardCapabilityLabels: Record<string, string>;
  readonly guardAssignmentLabels: Record<string, string>;
}

const COPY: Record<Locale, ResourcesCopy> = {
  ru: {
    title: "Ресурсы и проверка прав бота",
    subtitle:
      "Регистрация целевых групп/каналов сообщества, проверка прав контроля и обновление метаданных с CAS-версией.",
    boundaryNotice:
      "Проверка ресурса подтверждает ТОЛЬКО права управления в целевом чате и никогда не читает и не раскрывает секреты хранения (custody).",
    guardDisclaimer:
      "Поля guard_capability и guard_assignment отражают серверную проекцию готовности в синтетическом контуре и не заявляют о реальном назначении охранного бота в Telegram.",
    refreshBtn: "Обновить список",
    registerSectionTitle: "Зарегистрировать новый ресурс",
    nameLabel: "Название ресурса",
    namePlaceholder: "Например: Основной чат сообщества",
    typeLabel: "Тип ресурса",
    typeGroup: "Группа (GROUP)",
    typeChannel: "Канал (CHANNEL)",
    chatIdLabel: "Синтетический ID чата (provider_chat_id)",
    chatIdPlaceholder: "-1002601001",
    chatIdHint:
      "Синтетические правила проверки: -1002601001 -> VERIFIED; -100999... (или insufficient) -> REJECTED (недостаточно прав); -100888... (или unknown) -> UNKNOWN (наблюдение не подтверждено).",
    stepUpRequiredHint:
      "Пройдите подтверждение Step-Up ниже перед регистрацией, проверкой прав или переименованием ресурса. Доказательство одноразовое и привязано к выбранному действию и ресурсу.",
    stepUpActiveHint: "Одноразовое доказательство Step-Up готово к использованию.",
    stepUpActionLabel: "Действие для подтверждения Step-Up",
    stepUpActionRegister: "Регистрация ресурса (CR-01.resource.register.v1)",
    stepUpActionVerify: "Проверка контроля ресурса (CR-01.resource.control.verify.v1)",
    stepUpActionUpdate: "Обновление названия ресурса (CR-01.resource.update.v1)",
    stepUpTargetLabel: "Целевой ресурс для Step-Up",
    stepUpNoTargetsOption: "Нет зарегистрированных ресурсов",
    stepUpActiveBoundPrefix: "Доказательство привязано к",
    registerBtn: "Зарегистрировать ресурс",
    registeringBtn: "Регистрация…",
    listSectionTitle: "Зарегистрированные ресурсы",
    emptyTitle: "Ресурсы не найдены",
    emptyMessage: "В этом проекте ещё нет зарегистрированных ресурсов сообщества.",
    resourceIdLabel: "ID ресурса",
    typeKindLabel: "Тип / вид",
    roleLabel: "Роль ресурса",
    chatFieldLabel: "ID чата",
    chatNotSet: "Не указан",
    versionLabel: "Версия (CAS)",
    evidenceLabel: "ID подтверждения (evidence_id)",
    reasonCodeLabel: "Код причины",
    observedAtLabel: "Время наблюдения (UTC)",
    neverObserved: "Наблюдение ещё не зафиксировано",
    botRightsHeading: "Права бота в целевом чате (bot_rights)",
    botRightsHint:
      "Отсутствие наблюдения (Не наблюдалось) отделено от подтверждённого отказа (Отклонено).",
    rightAdmin: "Администратор (is_administrator)",
    rightInvite: "Приглашение участников (can_invite_users)",
    rightRestrict: "Ограничение участников (can_restrict_members)",
    rightDelete: "Удаление сообщений (can_delete_messages)",
    rightPost: "Публикация сообщений (can_post_messages)",
    triTrue: "Подтверждено",
    triFalse: "Отклонено",
    triUnknown: "Не наблюдалось",
    guardCapabilityLabel: "Готовность защиты (guard_capability)",
    guardAssignmentLabel: "Назначение защиты (guard_assignment)",
    verifySectionLabel: "Проверка контроля (CR-01.resource.control.verify.v1)",
    verifyChatPlaceholder: "-1002601001 / -1009990001 / -1008880001",
    verifyBtn: "Проверить права",
    verifyingBtn: "Проверка…",
    renameSectionLabel: "Переименование / настройка (CAS expected_version)",
    renamePlaceholder: "Новое название ресурса",
    updateBtn: "Сохранить название",
    updatingBtn: "Сохранение…",
    registerSuccess: "Ресурс зарегистрирован в состоянии STAGED.",
    verifySuccessPrefix: "Результат проверки ресурса",
    updateSuccess: "Название ресурса обновлено на сервере.",
    versionConflictHint:
      "Обнаружен конфликт версий (409 VERSION_CONFLICT). Обновите список ресурсов и повторите изменение.",
    missingChatError: "Укажите синтетический ID чата (например, -1002601001).",
    missingNameError: "Укажите корректное название ресурса.",
    stateLabels: {
      STAGED: "Подготовлен (STAGED)",
      VERIFIED: "Подтверждён (VERIFIED)",
      REJECTED: "Отклонён (REJECTED)",
      UNKNOWN: "Неизвестно (UNKNOWN)",
      ACTIVE: "Активен (ACTIVE)",
    },
    guardCapabilityLabels: {
      CAPABLE: "Достаточно прав (CAPABLE)",
      INSUFFICIENT: "Недостаточно прав (INSUFFICIENT)",
      UNKNOWN: "Не подтверждено (UNKNOWN)",
    },
    guardAssignmentLabels: {
      ASSIGNED: "Готов к назначению (ASSIGNED)",
      UNASSIGNED: "Не назначен (UNASSIGNED)",
      UNKNOWN: "Неизвестно (UNKNOWN)",
    },
  },
  en: {
    title: "Resources & Bot Control Verification",
    subtitle:
      "Register target community groups/channels, verify chat control rights, and configure metadata with CAS versioning.",
    boundaryNotice:
      "Resource verification confirms target chat control rights ONLY and never reads or exposes secret custody credentials.",
    guardDisclaimer:
      "guard_capability and guard_assignment reflect synthetic server policy readiness only and never claim a live Telegram guard appointment.",
    refreshBtn: "Refresh List",
    registerSectionTitle: "Register New Resource",
    nameLabel: "Resource Name",
    namePlaceholder: "e.g. Primary Community Group",
    typeLabel: "Resource Type",
    typeGroup: "Group (GROUP)",
    typeChannel: "Channel (CHANNEL)",
    chatIdLabel: "Synthetic Provider Chat ID (provider_chat_id)",
    chatIdPlaceholder: "-1002601001",
    chatIdHint:
      "Synthetic verification rules: -1002601001 -> VERIFIED; -100999... (or insufficient) -> REJECTED (insufficient bot rights); -100888... (or unknown) -> UNKNOWN (observation unconfirmed).",
    stepUpRequiredHint:
      "Complete Step-Up verification below before registering, verifying, or renaming a resource. Each proof is single-use and bound to the selected command and target resource.",
    stepUpActiveHint: "Single-use Step-Up proof is active and ready for one mutation.",
    stepUpActionLabel: "Step-Up Target Action",
    stepUpActionRegister: "Register resource (CR-01.resource.register.v1)",
    stepUpActionVerify: "Verify resource control (CR-01.resource.control.verify.v1)",
    stepUpActionUpdate: "Update resource name (CR-01.resource.update.v1)",
    stepUpTargetLabel: "Step-Up Target Resource",
    stepUpNoTargetsOption: "No registered resources",
    stepUpActiveBoundPrefix: "Proof bound to",
    registerBtn: "Register Resource",
    registeringBtn: "Registering…",
    listSectionTitle: "Registered Resources",
    emptyTitle: "No Resources Found",
    emptyMessage: "No community resources have been registered in this project yet.",
    resourceIdLabel: "Resource ID",
    typeKindLabel: "Type / Kind",
    roleLabel: "Resource Role",
    chatFieldLabel: "Provider Chat ID",
    chatNotSet: "Not set",
    versionLabel: "Version (CAS)",
    evidenceLabel: "Verification Evidence ID",
    reasonCodeLabel: "Reason Code",
    observedAtLabel: "Observed At (UTC)",
    neverObserved: "Not yet observed",
    botRightsHeading: "Bot Rights in Target Chat (bot_rights)",
    botRightsHint:
      "Missing observation (Not observed) is strictly separated from confirmed denial (Denied).",
    rightAdmin: "Administrator (is_administrator)",
    rightInvite: "Invite Users (can_invite_users)",
    rightRestrict: "Restrict Members (can_restrict_members)",
    rightDelete: "Delete Messages (can_delete_messages)",
    rightPost: "Post Messages (can_post_messages)",
    triTrue: "Confirmed",
    triFalse: "Denied",
    triUnknown: "Not observed",
    guardCapabilityLabel: "Guard Capability (guard_capability)",
    guardAssignmentLabel: "Guard Assignment (guard_assignment)",
    verifySectionLabel: "Verify Control (CR-01.resource.control.verify.v1)",
    verifyChatPlaceholder: "-1002601001 / -1009990001 / -1008880001",
    verifyBtn: "Verify Control",
    verifyingBtn: "Verifying…",
    renameSectionLabel: "Rename / Configure (CAS expected_version)",
    renamePlaceholder: "New resource name",
    updateBtn: "Save Name",
    updatingBtn: "Saving…",
    registerSuccess: "Resource registered in STAGED state.",
    verifySuccessPrefix: "Resource verification outcome",
    updateSuccess: "Resource name updated on the server.",
    versionConflictHint:
      "Version conflict detected (409 VERSION_CONFLICT). Refresh the resource list before retrying.",
    missingChatError: "Enter a synthetic provider chat ID (e.g. -1002601001).",
    missingNameError: "Enter a valid resource name.",
    stateLabels: {
      STAGED: "Staged (STAGED)",
      VERIFIED: "Verified (VERIFIED)",
      REJECTED: "Rejected (REJECTED)",
      UNKNOWN: "Unknown (UNKNOWN)",
      ACTIVE: "Active (ACTIVE)",
    },
    guardCapabilityLabels: {
      CAPABLE: "Capable (CAPABLE)",
      INSUFFICIENT: "Insufficient (INSUFFICIENT)",
      UNKNOWN: "Unknown (UNKNOWN)",
    },
    guardAssignmentLabels: {
      ASSIGNED: "Policy Assigned (ASSIGNED)",
      UNASSIGNED: "Unassigned (UNASSIGNED)",
      UNKNOWN: "Unknown (UNKNOWN)",
    },
  },
};

function resourceStateMeta(
  state: string,
  copy: ResourcesCopy,
): { tone: StatusTone; icon: string; label: string } {
  const label = copy.stateLabels[state] ?? state;
  switch (state) {
    case "VERIFIED":
    case "ACTIVE":
      return { tone: "ok", icon: "✓", label };
    case "REJECTED":
      return { tone: "danger", icon: "×", label };
    case "UNKNOWN":
      return { tone: "warn", icon: "?", label };
    case "STAGED":
      return { tone: "info", icon: "i", label };
    default:
      return { tone: "neutral", icon: "•", label };
  }
}

function triStateMeta(
  value: boolean | null | undefined,
  copy: ResourcesCopy,
): { tone: StatusTone; icon: string; label: string } {
  if (value === true) {
    return { tone: "ok", icon: "✓", label: copy.triTrue };
  }
  if (value === false) {
    return { tone: "danger", icon: "×", label: copy.triFalse };
  }
  return { tone: "warn", icon: "?", label: copy.triUnknown };
}

function guardCapabilityMeta(
  value: string,
  copy: ResourcesCopy,
): { tone: StatusTone; icon: string; label: string } {
  const label = copy.guardCapabilityLabels[value] ?? value;
  if (value === "CAPABLE") {
    return { tone: "ok", icon: "✓", label };
  }
  if (value === "INSUFFICIENT") {
    return { tone: "danger", icon: "×", label };
  }
  return { tone: "warn", icon: "?", label };
}

function guardAssignmentMeta(
  value: string,
  copy: ResourcesCopy,
): { tone: StatusTone; icon: string; label: string } {
  const label = copy.guardAssignmentLabels[value] ?? value;
  if (value === "ASSIGNED") {
    return { tone: "info", icon: "i", label };
  }
  if (value === "UNASSIGNED") {
    return { tone: "neutral", icon: "•", label };
  }
  return { tone: "warn", icon: "?", label };
}

function normalizeError(err: unknown): ApiError {
  if (isApiError(err)) {
    return err;
  }
  return {
    code: "UNKNOWN",
    retryable: false,
  };
}

/**
 * Resource Registration & Control Verification Panel (DEV-26 S6 — FC-BYOB-RESOURCE).
 *
 * Security & truthfulness invariants:
 * - Zero browser storage or URL secret persistence.
 * - Single-use Step-Up proof is cleared and StepUpPanel reset after each mutation.
 * - Strictly separates `VERIFIED` / `REJECTED` / `UNKNOWN` states and tri-state
 *   `bot_rights` (never conflating missing observation with confirmed denial).
 * - Never claims live Telegram guard appointment or reads/exposes secret custody.
 */
export function ResourcesPanel(props: ResourcesPanelProps) {
  const { operatorUI, sessionKey } = useSession();
  if (operatorUI && props.tenantId.startsWith("ft-project-")) {
    return <ProjectResources key={JSON.stringify([sessionKey, props.tenantId, props.communityId])} {...props} />;
  }
  return <ManagementResources {...props} />;
}

function ManagementResources({
  tenantId,
  communityId,
  onResourcesChanged,
}: ResourcesPanelProps) {
  const { locale, formatUtcDateTime, translateErrorCode } = useI18n();
  const { announce } = useLiveAnnouncer();
  const copy = COPY[locale];

  const [resources, setResources] = useState<readonly ManagedResourceItem[]>([]);
  const [loading, setLoading] = useState<boolean>(true);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  const [nameInput, setNameInput] = useState<string>("");
  const [typeInput, setTypeInput] = useState<"GROUP" | "CHANNEL">("GROUP");
  const [chatInput, setChatInput] = useState<string>("");

  const [stepUpCommandId, setStepUpCommandId] = useState<ResourceStepUpCommandId>(
    "CR-01.resource.register.v1",
  );
  const [stepUpTargetResourceId, setStepUpTargetResourceId] = useState<string>("");
  const [stepUpProof, setStepUpProof] = useState<BoundStepUpProof | null>(null);
  const [stepUpResetKey, setStepUpResetKey] = useState<number>(0);

  const [registerBusy, setRegisterBusy] = useState<boolean>(false);
  const [verifyBusyId, setVerifyBusyId] = useState<string | null>(null);
  const [updateBusyId, setUpdateBusyId] = useState<string | null>(null);

  const [verifyChatInputs, setVerifyChatInputs] = useState<Record<string, string>>({});
  const [renameInputs, setRenameInputs] = useState<Record<string, string>>({});

  const [mutationError, setMutationError] = useState<ApiError | null>(null);
  const [validationMessage, setValidationMessage] = useState<string | null>(null);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);
  const [lastVerification, setLastVerification] =
    useState<ResourceControlVerifyResult | null>(null);

  const resetSingleUseProof = useCallback(() => {
    setStepUpProof(null);
    setStepUpResetKey((prev) => prev + 1);
  }, []);

  const fetchList = useCallback(async () => {
    if (!tenantId) {
      setResources([]);
      setLoading(false);
      return;
    }
    setLoading(true);
    setLoadError(null);
    try {
      const env = await readResources(tenantId);
      setResources(env.result.items);
      setVerifyChatInputs((prev) => {
        const next: Record<string, string> = { ...prev };
        for (const item of env.result.items) {
          if (next[item.resource_id] === undefined) {
            next[item.resource_id] = item.provider_chat_id ?? "";
          }
        }
        return next;
      });
      setRenameInputs((prev) => {
        const next: Record<string, string> = { ...prev };
        for (const item of env.result.items) {
          if (next[item.resource_id] === undefined) {
            next[item.resource_id] = item.name;
          }
        }
        return next;
      });
    } catch (rawErr) {
      setLoadError(normalizeError(rawErr));
    } finally {
      setLoading(false);
    }
  }, [tenantId]);

  useEffect(() => {
    resetSingleUseProof();
    setStepUpCommandId("CR-01.resource.register.v1");
    setStepUpTargetResourceId("");
    setMutationError(null);
    setValidationMessage(null);
    setStatusNotice(null);
    setLastVerification(null);
    setVerifyChatInputs({});
    setRenameInputs({});
    void fetchList();
  }, [fetchList, resetSingleUseProof, tenantId]);

  useEffect(() => {
    if (resources.length === 0) {
      if (stepUpTargetResourceId !== "") {
        setStepUpTargetResourceId("");
      }
      return;
    }
    const stillExists = resources.some((item) => item.resource_id === stepUpTargetResourceId);
    if (!stillExists) {
      setStepUpTargetResourceId(resources[0].resource_id);
    }
  }, [resources, stepUpTargetResourceId]);

  useEffect(() => {
    setStepUpProof(null);
  }, [stepUpCommandId, stepUpTargetResourceId]);

  const boundTargetForCommand =
    stepUpCommandId === "CR-01.resource.register.v1" || !stepUpTargetResourceId
      ? undefined
      : stepUpTargetResourceId;

  const handleStepUpReady = useCallback(
    (payload: StepUpReadyPayload) => {
      setStepUpProof({
        proofId: payload.proofId,
        commandId: stepUpCommandId,
        targetId: boundTargetForCommand ?? null,
      });
      setMutationError(null);
      setValidationMessage(null);
    },
    [boundTargetForCommand, stepUpCommandId],
  );

  const handleRegister = async (ev: FormEvent) => {
    ev.preventDefault();
    setMutationError(null);
    setValidationMessage(null);
    setStatusNotice(null);

    const trimmedName = nameInput.trim();
    if (!trimmedName) {
      setValidationMessage(copy.missingNameError);
      return;
    }
    if (!stepUpProof || stepUpProof.commandId !== "CR-01.resource.register.v1") {
      setValidationMessage(copy.stepUpRequiredHint);
      return;
    }

    const activeProof = stepUpProof.proofId;
    const trimmedChat = chatInput.trim();
    setRegisterBusy(true);
    try {
      const env = await registerResource({
        tenant_id: tenantId,
        community_id: communityId,
        name: trimmedName,
        resource_type: typeInput,
        provider_chat_id: trimmedChat.length > 0 ? trimmedChat : undefined,
        proof_id: activeProof,
      });
      resetSingleUseProof();
      setNameInput("");
      setChatInput("");
      setStatusNotice(`${copy.registerSuccess} (${env.result.resource_id})`);
      announce(copy.registerSuccess, "polite");
      await fetchList();
      await onResourcesChanged?.();
    } catch (rawErr) {
      resetSingleUseProof();
      const apiErr = normalizeError(rawErr);
      setMutationError(apiErr);
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setRegisterBusy(false);
    }
  };

  const handleVerify = async (resource: ManagedResourceItem) => {
    setMutationError(null);
    setValidationMessage(null);
    setStatusNotice(null);

    if (
      !stepUpProof ||
      stepUpProof.commandId !== "CR-01.resource.control.verify.v1" ||
      stepUpProof.targetId !== resource.resource_id
    ) {
      setValidationMessage(copy.stepUpRequiredHint);
      return;
    }

    const targetChatId = (
      verifyChatInputs[resource.resource_id] ??
      resource.provider_chat_id ??
      ""
    ).trim();
    if (!targetChatId) {
      setValidationMessage(copy.missingChatError);
      return;
    }

    const activeProof = stepUpProof.proofId;
    setVerifyBusyId(resource.resource_id);
    try {
      const env = await verifyResourceControl({
        tenant_id: tenantId,
        resource_id: resource.resource_id,
        provider_chat_id: targetChatId,
        expected_version: resource.version,
        proof_id: activeProof,
      });
      resetSingleUseProof();
      setLastVerification(env.result);
      const outcomeMsg = `${copy.verifySuccessPrefix}: ${env.result.state} (${env.result.reason_code})`;
      setStatusNotice(outcomeMsg);
      announce(outcomeMsg, env.result.state === "VERIFIED" ? "polite" : "assertive");
      await fetchList();
      await onResourcesChanged?.();
    } catch (rawErr) {
      resetSingleUseProof();
      const apiErr = normalizeError(rawErr);
      setMutationError(apiErr);
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setVerifyBusyId(null);
    }
  };

  const handleUpdate = async (resource: ManagedResourceItem) => {
    setMutationError(null);
    setValidationMessage(null);
    setStatusNotice(null);

    if (
      !stepUpProof ||
      stepUpProof.commandId !== "CR-01.resource.update.v1" ||
      stepUpProof.targetId !== resource.resource_id
    ) {
      setValidationMessage(copy.stepUpRequiredHint);
      return;
    }

    const nextName = (renameInputs[resource.resource_id] ?? resource.name).trim();
    if (!nextName) {
      setValidationMessage(copy.missingNameError);
      return;
    }

    const activeProof = stepUpProof.proofId;
    setUpdateBusyId(resource.resource_id);
    try {
      const env = await updateResource({
        tenant_id: tenantId,
        resource_id: resource.resource_id,
        name: nextName,
        expected_version: resource.version,
        proof_id: activeProof,
      });
      resetSingleUseProof();
      setStatusNotice(`${copy.updateSuccess} (v${env.result.version})`);
      announce(copy.updateSuccess, "polite");
      await fetchList();
      await onResourcesChanged?.();
    } catch (rawErr) {
      resetSingleUseProof();
      const apiErr = normalizeError(rawErr);
      setMutationError(apiErr);
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setUpdateBusyId(null);
    }
  };

  const isAnyMutationBusy =
    registerBusy || verifyBusyId !== null || updateBusyId !== null;
  const hasRegisterProof =
    stepUpProof !== null && stepUpProof.commandId === "CR-01.resource.register.v1";

  return (
    <section
      className="stack-md"
      data-testid="resources-panel"
      aria-labelledby="resources-panel-heading"
    >
      {/* Header & Security Boundary Card */}
      <div className="card stack-sm">
        <div className="row-between">
          <div className="stack-xs">
            <h2 id="resources-panel-heading" style={{ margin: 0, fontSize: "1.125rem" }}>
              {copy.title}
            </h2>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="resources-refresh-btn"
            disabled={loading || isAnyMutationBusy}
            onClick={() => void fetchList()}
          >
            {copy.refreshBtn}
          </button>
        </div>

        <div
          className="card-subtle state-panel stack-xs"
          data-testid="resources-boundary-notice"
          role="note"
        >
          <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
            {copy.boundaryNotice}
          </p>
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.guardDisclaimer}
          </p>
        </div>
      </div>

      {/* Shared Single-Use Step-Up Panel for Resource Mutations */}
      <div className="card stack-sm">
        <div className="row-wrap">
          <div style={{ flex: "1 1 220px", minWidth: 0 }}>
            <label className="field-label" htmlFor="resource-stepup-action-field">
              {copy.stepUpActionLabel}
            </label>
            <select
              id="resource-stepup-action-field"
              className="field-select"
              data-testid="resource-stepup-action-select"
              value={stepUpCommandId}
              disabled={isAnyMutationBusy}
              onChange={(ev) => {
                const value = ev.target.value;
                if (
                  value === "CR-01.resource.register.v1" ||
                  value === "CR-01.resource.control.verify.v1" ||
                  value === "CR-01.resource.update.v1"
                ) {
                  setStepUpCommandId(value);
                }
              }}
            >
              <option value="CR-01.resource.register.v1">
                {copy.stepUpActionRegister}
              </option>
              <option value="CR-01.resource.control.verify.v1">
                {copy.stepUpActionVerify}
              </option>
              <option value="CR-01.resource.update.v1">
                {copy.stepUpActionUpdate}
              </option>
            </select>
          </div>

          {stepUpCommandId !== "CR-01.resource.register.v1" && (
            <div style={{ flex: "1 1 220px", minWidth: 0 }}>
              <label className="field-label" htmlFor="resource-stepup-target-field">
                {copy.stepUpTargetLabel}
              </label>
              <select
                id="resource-stepup-target-field"
                className="field-select"
                data-testid="resource-stepup-target-select"
                value={stepUpTargetResourceId}
                disabled={isAnyMutationBusy || resources.length === 0}
                onChange={(ev) => setStepUpTargetResourceId(ev.target.value)}
              >
                {resources.length === 0 ? (
                  <option value="">{copy.stepUpNoTargetsOption}</option>
                ) : (
                  resources.map((item) => (
                    <option key={item.resource_id} value={item.resource_id}>
                      {item.name} ({item.resource_id})
                    </option>
                  ))
                )}
              </select>
            </div>
          )}
        </div>

        <StepUpPanel
          key={stepUpResetKey}
          scope={{ kind: "TENANT", tenant_id: tenantId }}
          intentCommandId={stepUpCommandId}
          intentTargetId={boundTargetForCommand}
          testIdPrefix="resource-stepup"
          disabled={
            isAnyMutationBusy ||
            (stepUpCommandId !== "CR-01.resource.register.v1" &&
              !stepUpTargetResourceId)
          }
          onReady={handleStepUpReady}
        />
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {stepUpProof
            ? `${copy.stepUpActiveHint} (${copy.stepUpActiveBoundPrefix}: ${stepUpProof.commandId}${
                stepUpProof.targetId ? ` / ${stepUpProof.targetId}` : ""
              })`
            : copy.stepUpRequiredHint}
        </p>
      </div>

      {/* Mutation Validation / Outcome Feedback */}
      {validationMessage && (
        <div
          className="card state-panel state-panel--warn"
          role="alert"
          data-testid="resources-validation-error"
        >
          <p className="text-sm" style={{ margin: 0 }}>
            {validationMessage}
          </p>
        </div>
      )}

      {mutationError && (
        <ErrorState
          code={mutationError.code}
          detail={
            mutationError.code === "VERSION_CONFLICT"
              ? copy.versionConflictHint
              : undefined
          }
          correlationId={mutationError.correlation_id}
          retryable={true}
          onRetry={() => void fetchList()}
          retryLabel={copy.refreshBtn}
          testId="resources-mutation-error"
        />
      )}

      {statusNotice && (
        <div
          className="card state-panel state-panel--ok stack-xs"
          role="status"
          aria-live="polite"
          data-testid="resources-status-notice"
        >
          <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
            {statusNotice}
          </p>
          {lastVerification && (
            <p className="text-xs text-muted mono-id" style={{ margin: 0 }}>
              {lastVerification.resource_id} | {lastVerification.state} |{" "}
              {lastVerification.reason_code}
              {lastVerification.evidence_id ? ` | ${lastVerification.evidence_id}` : ""}
            </p>
          )}
        </div>
      )}

      {/* Register New Resource Form */}
      <form
        className="card stack-sm"
        data-testid="resource-register-form"
        onSubmit={(ev) => void handleRegister(ev)}
        noValidate
      >
        <h3 style={{ margin: 0, fontSize: "1rem" }}>{copy.registerSectionTitle}</h3>

        <div>
          <label className="field-label" htmlFor="resource-name-field">
            {copy.nameLabel}
          </label>
          <input
            id="resource-name-field"
            type="text"
            className="field-input"
            data-testid="resource-name-input"
            value={nameInput}
            placeholder={copy.namePlaceholder}
            disabled={registerBusy}
            onChange={(ev) => setNameInput(ev.target.value)}
          />
        </div>

        <div>
          <label className="field-label" htmlFor="resource-type-field">
            {copy.typeLabel}
          </label>
          <select
            id="resource-type-field"
            className="field-select"
            data-testid="resource-type-select"
            value={typeInput}
            disabled={registerBusy}
            onChange={(ev) =>
              setTypeInput(ev.target.value === "CHANNEL" ? "CHANNEL" : "GROUP")
            }
          >
            <option value="GROUP">{copy.typeGroup}</option>
            <option value="CHANNEL">{copy.typeChannel}</option>
          </select>
        </div>

        <div>
          <label className="field-label" htmlFor="resource-chat-field">
            {copy.chatIdLabel}
          </label>
          <input
            id="resource-chat-field"
            type="text"
            className="field-input"
            data-testid="resource-chat-input"
            value={chatInput}
            placeholder={copy.chatIdPlaceholder}
            disabled={registerBusy}
            onChange={(ev) => setChatInput(ev.target.value)}
          />
          <p className="text-xs text-muted" style={{ margin: "4px 0 0" }}>
            {copy.chatIdHint}
          </p>
        </div>

        <div className="row-wrap">
          <button
            type="submit"
            className="btn btn-primary touch-target"
            data-testid="resource-register-btn"
            disabled={
              registerBusy || !hasRegisterProof || nameInput.trim().length === 0
            }
          >
            {registerBusy ? copy.registeringBtn : copy.registerBtn}
          </button>
        </div>
      </form>

      {/* Registered Resources List */}
      <div className="card stack-sm">
        <div className="row-between">
          <h3 style={{ margin: 0, fontSize: "1rem" }}>{copy.listSectionTitle}</h3>
          <StatusBadge
            tone={resources.length > 0 ? "info" : "neutral"}
            icon={resources.length > 0 ? "i" : "•"}
            label={String(resources.length)}
            testId="resources-count-badge"
          />
        </div>

        {loading && <LoadingState testId="resources-loading" />}

        {!loading && loadError && (
          <ErrorState
            code={loadError.code}
            correlationId={loadError.correlation_id}
            retryable={loadError.retryable}
            onRetry={() => void fetchList()}
            testId="resources-load-error"
          />
        )}

        {!loading && !loadError && resources.length === 0 && (
          <EmptyState
            title={copy.emptyTitle}
            message={copy.emptyMessage}
            actionLabel={copy.refreshBtn}
            onAction={() => void fetchList()}
            testId="resources-empty"
          />
        )}

        {!loading && !loadError && resources.length > 0 && (
          <div className="stack-md" data-testid="resources-list">
            {resources.map((resource) => {
              const stateMeta = resourceStateMeta(resource.state, copy);
              const adminRight = triStateMeta(resource.is_administrator, copy);
              const inviteRight = triStateMeta(resource.can_invite_users, copy);
              // Additional Telegram moderation rights are not returned as booleans by the
              // synthetic control-verify contract; render them explicitly as "Not observed"
              // rather than conflating missing observation with confirmed denial.
              const restrictRight = triStateMeta(null, copy);
              const deleteRight = triStateMeta(null, copy);
              const postRight = triStateMeta(null, copy);
              const guardCap = guardCapabilityMeta(resource.guard_capability, copy);
              const guardAssign = guardAssignmentMeta(resource.guard_assignment, copy);
              const currentVerifyChat =
                verifyChatInputs[resource.resource_id] ??
                resource.provider_chat_id ??
                "";
              const currentRename =
                renameInputs[resource.resource_id] ?? resource.name;
              const isVerifying = verifyBusyId === resource.resource_id;
              const isUpdating = updateBusyId === resource.resource_id;
              const hasVerifyProof =
                stepUpProof !== null &&
                stepUpProof.commandId === "CR-01.resource.control.verify.v1" &&
                stepUpProof.targetId === resource.resource_id;
              const hasUpdateProof =
                stepUpProof !== null &&
                stepUpProof.commandId === "CR-01.resource.update.v1" &&
                stepUpProof.targetId === resource.resource_id;

              return (
                <article
                  key={resource.resource_id}
                  className="card-subtle stack-sm"
                  data-testid={`resource-item-${resource.resource_id}`}
                >
                  <div className="row-between">
                    <div className="stack-xs">
                      <strong className="text-base">{resource.name}</strong>
                      <code className="mono-id">{resource.resource_id}</code>
                    </div>
                    <StatusBadge
                      tone={stateMeta.tone}
                      icon={stateMeta.icon}
                      label={stateMeta.label}
                      testId={`resource-state-badge-${resource.resource_id}`}
                    />
                  </div>

                  {/* Resource Core Metadata */}
                  <dl className="status-dl">
                    <div className="status-dl-row">
                      <dt>{copy.typeKindLabel}</dt>
                      <dd>
                        <span>{resource.resource_type}</span> /{" "}
                        <code className="mono-id">{resource.kind}</code>
                      </dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.roleLabel}</dt>
                      <dd>{resource.role}</dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.chatFieldLabel}</dt>
                      <dd>
                        {resource.provider_chat_id ? (
                          <code className="mono-id">{resource.provider_chat_id}</code>
                        ) : (
                          <span className="text-muted">{copy.chatNotSet}</span>
                        )}
                      </dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.versionLabel}</dt>
                      <dd>
                        <code className="mono-id">v{resource.version}</code>
                      </dd>
                    </div>
                    {resource.evidence_id && (
                      <div className="status-dl-row">
                        <dt>{copy.evidenceLabel}</dt>
                        <dd>
                          <code className="mono-id">{resource.evidence_id}</code>
                        </dd>
                      </div>
                    )}
                    {resource.reason_code && (
                      <div className="status-dl-row">
                        <dt>{copy.reasonCodeLabel}</dt>
                        <dd>
                          <code className="mono-id">{resource.reason_code}</code>
                        </dd>
                      </div>
                    )}
                    <div className="status-dl-row">
                      <dt>{copy.observedAtLabel}</dt>
                      <dd data-testid={`resource-observed-at-${resource.resource_id}`}>
                        {resource.observed_at
                          ? formatUtcDateTime(resource.observed_at)
                          : copy.neverObserved}
                      </dd>
                    </div>
                  </dl>

                  {/* Distinct Bot Rights Indicators */}
                  <div
                    className="card stack-xs"
                    data-testid={`resource-bot-rights-${resource.resource_id}`}
                  >
                    <strong className="text-sm">{copy.botRightsHeading}</strong>
                    <p className="text-xs text-muted" style={{ margin: 0 }}>
                      {copy.botRightsHint}
                    </p>
                    <dl className="status-dl">
                      <div className="status-dl-row">
                        <dt>{copy.rightAdmin}</dt>
                        <dd>
                          <StatusBadge
                            tone={adminRight.tone}
                            icon={adminRight.icon}
                            label={adminRight.label}
                            testId={`resource-right-admin-${resource.resource_id}`}
                          />
                        </dd>
                      </div>
                      <div className="status-dl-row">
                        <dt>{copy.rightInvite}</dt>
                        <dd>
                          <StatusBadge
                            tone={inviteRight.tone}
                            icon={inviteRight.icon}
                            label={inviteRight.label}
                            testId={`resource-right-invite-${resource.resource_id}`}
                          />
                        </dd>
                      </div>
                      <div className="status-dl-row">
                        <dt>{copy.rightRestrict}</dt>
                        <dd>
                          <StatusBadge
                            tone={restrictRight.tone}
                            icon={restrictRight.icon}
                            label={restrictRight.label}
                            testId={`resource-right-restrict-${resource.resource_id}`}
                          />
                        </dd>
                      </div>
                      <div className="status-dl-row">
                        <dt>{copy.rightDelete}</dt>
                        <dd>
                          <StatusBadge
                            tone={deleteRight.tone}
                            icon={deleteRight.icon}
                            label={deleteRight.label}
                            testId={`resource-right-delete-${resource.resource_id}`}
                          />
                        </dd>
                      </div>
                      <div className="status-dl-row">
                        <dt>{copy.rightPost}</dt>
                        <dd>
                          <StatusBadge
                            tone={postRight.tone}
                            icon={postRight.icon}
                            label={postRight.label}
                            testId={`resource-right-post-${resource.resource_id}`}
                          />
                        </dd>
                      </div>
                      <div className="status-dl-row">
                        <dt>{copy.guardCapabilityLabel}</dt>
                        <dd>
                          <StatusBadge
                            tone={guardCap.tone}
                            icon={guardCap.icon}
                            label={guardCap.label}
                            testId={`resource-guard-capability-${resource.resource_id}`}
                          />
                        </dd>
                      </div>
                      <div className="status-dl-row">
                        <dt>{copy.guardAssignmentLabel}</dt>
                        <dd>
                          <StatusBadge
                            tone={guardAssign.tone}
                            icon={guardAssign.icon}
                            label={guardAssign.label}
                            testId={`resource-guard-assignment-${resource.resource_id}`}
                          />
                        </dd>
                      </div>
                    </dl>
                  </div>

                  {/* Verify Control Action */}
                  <div className="stack-xs">
                    <label
                      className="field-label"
                      htmlFor={`verify-chat-${resource.resource_id}`}
                    >
                      {copy.verifySectionLabel}
                    </label>
                    <div className="row-wrap">
                      <input
                        id={`verify-chat-${resource.resource_id}`}
                        type="text"
                        className="field-input"
                        style={{ flex: "1 1 180px" }}
                        data-testid={`resource-verify-chat-input-${resource.resource_id}`}
                        value={currentVerifyChat}
                        placeholder={copy.verifyChatPlaceholder}
                        disabled={isVerifying || isAnyMutationBusy}
                        onChange={(ev) =>
                          setVerifyChatInputs((prev) => ({
                            ...prev,
                            [resource.resource_id]: ev.target.value,
                          }))
                        }
                      />
                      <button
                        type="button"
                        className="btn btn-primary touch-target"
                        data-testid={`resource-verify-btn-${resource.resource_id}`}
                        disabled={
                          isVerifying ||
                          isAnyMutationBusy ||
                          !hasVerifyProof ||
                          currentVerifyChat.trim().length === 0
                        }
                        onClick={() => void handleVerify(resource)}
                      >
                        {isVerifying ? copy.verifyingBtn : copy.verifyBtn}
                      </button>
                    </div>
                  </div>

                  {/* Rename / Configure (CAS expected_version) */}
                  <div className="stack-xs">
                    <label
                      className="field-label"
                      htmlFor={`rename-res-${resource.resource_id}`}
                    >
                      {copy.renameSectionLabel}
                    </label>
                    <div className="row-wrap">
                      <input
                        id={`rename-res-${resource.resource_id}`}
                        type="text"
                        className="field-input"
                        style={{ flex: "1 1 180px" }}
                        data-testid={`resource-rename-input-${resource.resource_id}`}
                        value={currentRename}
                        placeholder={copy.renamePlaceholder}
                        disabled={isUpdating || isAnyMutationBusy}
                        onChange={(ev) =>
                          setRenameInputs((prev) => ({
                            ...prev,
                            [resource.resource_id]: ev.target.value,
                          }))
                        }
                      />
                      <button
                        type="button"
                        className="btn btn-secondary touch-target"
                        data-testid={`resource-update-btn-${resource.resource_id}`}
                        disabled={
                          isUpdating ||
                          isAnyMutationBusy ||
                          !hasUpdateProof ||
                          currentRename.trim().length === 0
                        }
                        onClick={() => void handleUpdate(resource)}
                      >
                        {isUpdating ? copy.updatingBtn : copy.updateBtn}
                      </button>
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </div>
    </section>
  );
}

export default ResourcesPanel;
