import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError } from "../api/client";
import {
  activateBinding,
  listBindings,
  readBinding,
  readCustodyStatus,
  readResources,
  stageBinding,
} from "../api/management";
import type {
  ApiError,
  BotBindingItem,
  CustodyReceiptStatusItem,
  ManagedResourceItem,
} from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { SafeDialog } from "../components/SafeDialog";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { StepUpPanel, type StepUpReadyPayload } from "../components/StepUpPanel";
import { useI18n, type Locale } from "../i18n";

export interface BotBindingPanelProps {
  readonly tenantId: string;
  readonly receipts?: readonly CustodyReceiptStatusItem[];
  readonly resources?: readonly ManagedResourceItem[];
  readonly onBindingChanged?: () => Promise<void> | void;
}

type BindingStepUpCommandId = "CR-01.binding.stage.v1" | "CR-01.binding.activate.v1";

interface BoundStepUpProof {
  readonly proof: StepUpReadyPayload;
  readonly commandId: BindingStepUpCommandId;
  readonly targetId: string | null;
}

interface ActionBanner {
  readonly kind: "staged" | "activated";
  readonly bindingId: string;
  readonly state: string;
  readonly version: number;
  readonly operationId: string;
  readonly correlationId: string;
  readonly botId?: string;
  readonly bindingEpoch?: number;
  readonly credentialEpoch?: number;
}

interface BindingDetailState {
  readonly open: boolean;
  readonly loading: boolean;
  readonly binding: BotBindingItem | null;
  readonly error: ApiError | null;
}

interface BotBindingCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly loadingList: string;
  readonly stageSectionTitle: string;
  readonly stageSectionHint: string;
  readonly receiptSelectLabel: string;
  readonly receiptEmptyOption: string;
  readonly noUsableReceipts: string;
  readonly resourceSelectLabel: string;
  readonly resourceEmptyOption: string;
  readonly noResources: string;
  readonly stepUpActionLabel: string;
  readonly stepUpActionStageOption: string;
  readonly stepUpActionActivateOption: string;
  readonly stepUpTargetLabel: string;
  readonly stepUpTargetEmptyOption: string;
  readonly stepUpNoStagedTargets: string;
  readonly stepUpActiveHint: string;
  readonly stepUpRequiredHint: string;
  readonly stageBtn: string;
  readonly stagingBtn: string;
  readonly listSectionTitle: string;
  readonly listEmptyTitle: string;
  readonly listEmptyMessage: string;
  readonly activateBtn: string;
  readonly activatingBtn: string;
  readonly inspectBtn: string;
  readonly unverifiedActivateHint: string;
  readonly verifiedReadyHint: string;
  readonly detailDialogTitle: string;
  readonly closeBtn: string;
  readonly fieldBindingId: string;
  readonly fieldProjectId: string;
  readonly fieldBotId: string;
  readonly fieldPrimaryResource: string;
  readonly fieldCustodyReceipt: string;
  readonly fieldBindingEpoch: string;
  readonly fieldCredentialEpoch: string;
  readonly fieldVersion: string;
  readonly fieldVerificationStatus: string;
  readonly fieldCheckedAt: string;
  readonly fieldExternalState: string;
  readonly fieldRights: string;
  readonly fieldGuardCapable: string;
  readonly fieldGuardAssigned: string;
  readonly fieldOperationId: string;
  readonly fieldCorrelationId: string;
  readonly yesLabel: string;
  readonly noLabel: string;
  readonly noneLabel: string;
  readonly notCheckedLabel: string;
  readonly stagedSuccessTitle: string;
  readonly activatedSuccessTitle: string;
  readonly conflictActivateDetail: string;
  readonly forbiddenDetail: string;
  readonly stepUpConsumedNotice: string;
  readonly bindingStates: Record<string, string>;
  readonly externalStates: Record<string, string>;
  readonly verificationLabels: {
    readonly verified: string;
    readonly rejected: string;
    readonly unknown: string;
    readonly staged: string;
    readonly unverified: string;
  };
}

const COPY: Record<Locale, BotBindingCopy> = {
  ru: {
    title: "Привязка бота (Staging и активация)",
    subtitle:
      "Связывайте сохранённый custody-receipt с зарегистрированным ресурсом в статусе STAGED, затем активируйте после подтверждения прав бота.",
    refreshBtn: "Обновить привязки",
    loadingList: "Загрузка привязок ботов с сервера…",
    stageSectionTitle: "Подготовка привязки (STAGED)",
    stageSectionHint:
      "Выберите пригодный custody-receipt (без передачи сырого токена) и целевой ресурс, затем пройдите одноразовое подтверждение Step-Up.",
    receiptSelectLabel: "Custody receipt (только проверенные)",
    receiptEmptyOption: "Выберите custody receipt…",
    noUsableReceipts:
      "Нет пригодных custody receipt в статусе STORED. Сначала передайте синтетический токен на вкладке Custody.",
    resourceSelectLabel: "Основной ресурс (группа / канал)",
    resourceEmptyOption: "Выберите ресурс…",
    noResources:
      "Нет зарегистрированных ресурсов для проекта. Сначала зарегистрируйте ресурс.",
    stepUpActionLabel: "Целевая команда для Step-Up",
    stepUpActionStageOption: "CR-01.binding.stage.v1 · Подготовка привязки (Stage)",
    stepUpActionActivateOption: "CR-01.binding.activate.v1 · Активация привязки (Activate)",
    stepUpTargetLabel: "Целевая STAGED-привязка для активации",
    stepUpTargetEmptyOption: "Нет STAGED-привязок…",
    stepUpNoStagedTargets:
      "Сначала подготовьте привязку в статусе STAGED, чтобы привязать Step-Up к её ID.",
    stepUpActiveHint:
      "Одноразовое подтверждение Step-Up привязано к выбранной команде и готово к выполнению.",
    stepUpRequiredHint:
      "Выберите целевую команду (и привязку для активации), затем пройдите одноразовое подтверждение Step-Up.",
    stageBtn: "Подготовить привязку (Stage)",
    stagingBtn: "Подготовка…",
    listSectionTitle: "Привязки ботов проекта",
    listEmptyTitle: "Привязки ещё не созданы",
    listEmptyMessage:
      "В этом проекте пока нет привязок ботов. Подготовьте первую привязку выше.",
    activateBtn: "Активировать привязку",
    activatingBtn: "Активация…",
    inspectBtn: "Проверить с сервера",
    unverifiedActivateHint:
      "Основной ресурс ещё не прошёл проверку прав (can_invite_users). Сервер отклонит активацию (409 INVALID_STATE) до подтверждения ресурса.",
    verifiedReadyHint:
      "Ресурс подтверждён сервером; при активации будет использовано доказательство проверки.",
    detailDialogTitle: "Актуальное состояние привязки (CR-01.binding.read.v1)",
    closeBtn: "Закрыть",
    fieldBindingId: "ID привязки",
    fieldProjectId: "Проект",
    fieldBotId: "Идентификатор бота",
    fieldPrimaryResource: "Основной ресурс",
    fieldCustodyReceipt: "Custody receipt",
    fieldBindingEpoch: "Эпоха привязки",
    fieldCredentialEpoch: "Эпоха ключа",
    fieldVersion: "Версия",
    fieldVerificationStatus: "Статус проверки ресурса",
    fieldCheckedAt: "Время проверки",
    fieldExternalState: "Внешний статус",
    fieldRights: "Права",
    fieldGuardCapable: "Готов к защите (guard_capable)",
    fieldGuardAssigned: "Защита назначена (guard_assigned)",
    fieldOperationId: "ID операции",
    fieldCorrelationId: "ID корреляции",
    yesLabel: "Да",
    noLabel: "Нет",
    noneLabel: "—",
    notCheckedLabel: "Ещё не проверялось",
    stagedSuccessTitle: "Привязка создана в статусе STAGED",
    activatedSuccessTitle: "Привязка переведена в статус ACTIVE",
    conflictActivateDetail:
      "Активация отклонена сервером: проверьте, что основной ресурс подтверждён (can_invite_users = true), версия привязки актуальна, и этот bot_id не активен в другом проекте.",
    forbiddenDetail:
      "Недостаточно серверных полномочий (binding.read / binding.manage) или истёк допуск Step-Up.",
    stepUpConsumedNotice:
      "Одноразовое доказательство Step-Up использовано и очищено; для следующей операции получите новое подтверждение.",
    bindingStates: {
      STAGED: "STAGED · Подготовлена",
      ACTIVE: "ACTIVE · Активна",
      DEGRADED: "DEGRADED · Деградация",
      DISABLED: "DISABLED · Отключена",
    },
    externalStates: {
      CONFIRMED: "CONFIRMED · Подтверждено",
      UNKNOWN: "UNKNOWN · Неизвестно",
      UNVERIFIED: "UNVERIFIED · Не проверено",
    },
    verificationLabels: {
      verified: "Подтверждён (can_invite_users)",
      rejected: "Отклонён (недостаточно прав)",
      unknown: "Статус наблюдения неизвестен",
      staged: "Не проверен (STAGED)",
      unverified: "Ожидает проверки ресурса",
    },
  },
  en: {
    title: "Bot Binding (Staging & Activation)",
    subtitle:
      "Bind a stored custody receipt to a registered resource in STAGED state, then activate once bot rights are verified.",
    refreshBtn: "Refresh Bindings",
    loadingList: "Loading bot bindings from server…",
    stageSectionTitle: "Stage New Binding (STAGED)",
    stageSectionHint:
      "Choose a usable stored custody receipt (no raw tokens handled) and target resource, then complete a single-use Step-Up check.",
    receiptSelectLabel: "Custody receipt (usable stored receipts)",
    receiptEmptyOption: "Select custody receipt…",
    noUsableReceipts:
      "No usable STORED custody receipts available. Intake a synthetic bot token in Custody first.",
    resourceSelectLabel: "Primary resource (group / channel)",
    resourceEmptyOption: "Select resource…",
    noResources:
      "No registered resources found for this project. Register a resource first.",
    stepUpActionLabel: "Target Step-Up command",
    stepUpActionStageOption: "CR-01.binding.stage.v1 · Stage Binding",
    stepUpActionActivateOption: "CR-01.binding.activate.v1 · Activate Binding",
    stepUpTargetLabel: "Target STAGED binding for activation",
    stepUpTargetEmptyOption: "No STAGED bindings available…",
    stepUpNoStagedTargets:
      "Stage a binding first so Step-Up verification can bind to its exact binding ID.",
    stepUpActiveHint:
      "Single-use Step-Up proof is bound to the selected command and target.",
    stepUpRequiredHint:
      "Select the target command (and STAGED binding for activation), then complete a fresh Step-Up check.",
    stageBtn: "Stage Binding",
    stagingBtn: "Staging…",
    listSectionTitle: "Project Bot Bindings",
    listEmptyTitle: "No bindings staged yet",
    listEmptyMessage:
      "This project has no bot bindings yet. Stage a binding above using a stored custody receipt.",
    activateBtn: "Activate Binding",
    activatingBtn: "Activating…",
    inspectBtn: "Read Live State",
    unverifiedActivateHint:
      "Primary resource rights (can_invite_users) are not verified yet. Server activation will honestly reject (409 INVALID_STATE) until verified.",
    verifiedReadyHint:
      "Primary resource is server-verified; activation will consume its verification evidence ID.",
    detailDialogTitle: "Live Binding Projection (CR-01.binding.read.v1)",
    closeBtn: "Close",
    fieldBindingId: "Binding ID",
    fieldProjectId: "Project ID",
    fieldBotId: "Bot ID",
    fieldPrimaryResource: "Primary Resource",
    fieldCustodyReceipt: "Custody Receipt",
    fieldBindingEpoch: "Binding Epoch",
    fieldCredentialEpoch: "Credential Epoch",
    fieldVersion: "Version",
    fieldVerificationStatus: "Resource Verification",
    fieldCheckedAt: "Checked At",
    fieldExternalState: "External State",
    fieldRights: "Rights",
    fieldGuardCapable: "Guard Capable",
    fieldGuardAssigned: "Guard Assigned",
    fieldOperationId: "Operation ID",
    fieldCorrelationId: "Correlation ID",
    yesLabel: "Yes",
    noLabel: "No",
    noneLabel: "—",
    notCheckedLabel: "Not yet checked",
    stagedSuccessTitle: "Binding created in STAGED state",
    activatedSuccessTitle: "Binding activated to ACTIVE state",
    conflictActivateDetail:
      "Server rejected activation: verify that the primary resource is VERIFIED with can_invite_users = true, binding version is current, and this bot_id is not already ACTIVE in another project.",
    forbiddenDetail:
      "Missing required server capability (binding.read / binding.manage) or invalid Step-Up proof.",
    stepUpConsumedNotice:
      "Single-use Step-Up proof consumed and cleared; mint a fresh proof for your next mutation.",
    bindingStates: {
      STAGED: "STAGED",
      ACTIVE: "ACTIVE",
      DEGRADED: "DEGRADED",
      DISABLED: "DISABLED",
    },
    externalStates: {
      CONFIRMED: "CONFIRMED",
      UNKNOWN: "UNKNOWN",
      UNVERIFIED: "UNVERIFIED",
    },
    verificationLabels: {
      verified: "Verified (can_invite_users)",
      rejected: "Rejected (insufficient rights)",
      unknown: "Observation unknown",
      staged: "Not verified (STAGED)",
      unverified: "Awaiting resource verification",
    },
  },
};

function bindingStateTone(state: string): StatusTone {
  switch (state) {
    case "ACTIVE":
      return "ok";
    case "STAGED":
      return "info";
    case "DEGRADED":
      return "warn";
    case "DISABLED":
      return "neutral";
    default:
      return "neutral";
  }
}

function externalStateTone(state: string): StatusTone {
  switch (state) {
    case "CONFIRMED":
      return "ok";
    case "UNKNOWN":
      return "warn";
    case "UNVERIFIED":
      return "neutral";
    default:
      return "neutral";
  }
}

function verificationTone(
  binding: BotBindingItem,
  resource: ManagedResourceItem | undefined,
): StatusTone {
  if (resource) {
    if (
      (resource.state === "VERIFIED" || resource.state === "ACTIVE") &&
      resource.can_invite_users === true
    ) {
      return "ok";
    }
    if (resource.state === "REJECTED") {
      return "danger";
    }
    if (resource.state === "UNKNOWN") {
      return "warn";
    }
    return "info";
  }
  if (binding.binding_state === "ACTIVE" && binding.guard_capable) {
    return "ok";
  }
  return "neutral";
}

function verificationLabel(
  binding: BotBindingItem,
  resource: ManagedResourceItem | undefined,
  copy: BotBindingCopy,
): string {
  if (resource) {
    if (
      (resource.state === "VERIFIED" || resource.state === "ACTIVE") &&
      resource.can_invite_users === true
    ) {
      return copy.verificationLabels.verified;
    }
    if (resource.state === "REJECTED") {
      return copy.verificationLabels.rejected;
    }
    if (resource.state === "UNKNOWN") {
      return copy.verificationLabels.unknown;
    }
    return copy.verificationLabels.staged;
  }
  if (binding.binding_state === "ACTIVE" && binding.guard_capable) {
    return copy.verificationLabels.verified;
  }
  return copy.verificationLabels.unverified;
}

function isStepUpErrorCode(code: string): boolean {
  const upper = code.toUpperCase();
  return (
    upper.includes("STEP_UP") ||
    upper.includes("PROOF") ||
    upper === "CHALLENGE_EXPIRED"
  );
}

/**
 * DEV-26 S5: Bot Binding Staging & Activation Panel (`FC-BYOB-BIND`).
 * - Root `data-testid="binding-panel"`.
 * - Loads `listBindings(tenantId)` + live `readBinding(tenantId, id)` inspection,
 *   and falls back to `readCustodyStatus(tenantId)` / `readResources(tenantId)` when
 *   props are omitted so the panel works both embedded and standalone.
 * - Enforces single-use Step-Up proof consumption and clears `proofId` after each
 *   mutation so subsequent steps (`activate`) mint a fresh proof cleanly.
 */
export function BotBindingPanel({
  tenantId,
  receipts,
  resources,
  onBindingChanged,
}: BotBindingPanelProps) {
  const { locale, formatUtcDateTime, translateErrorCode } = useI18n();
  const { announce } = useLiveAnnouncer();
  const copy = COPY[locale];

  const [loading, setLoading] = useState<boolean>(true);
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [bindings, setBindings] = useState<readonly BotBindingItem[]>([]);
  const [fetchedReceipts, setFetchedReceipts] = useState<readonly CustodyReceiptStatusItem[]>([]);
  const [fetchedResources, setFetchedResources] = useState<readonly ManagedResourceItem[]>([]);

  const [selectedReceiptId, setSelectedReceiptId] = useState<string>("");
  const [selectedResourceId, setSelectedResourceId] = useState<string>("");

  const [stepUpCommandId, setStepUpCommandId] = useState<BindingStepUpCommandId>(
    "CR-01.binding.stage.v1",
  );
  const [stepUpTargetBindingId, setStepUpTargetBindingId] = useState<string>("");
  const [stepUpProof, setStepUpProof] = useState<BoundStepUpProof | null>(null);
  const [stepUpKey, setStepUpKey] = useState<number>(0);

  const [staging, setStaging] = useState<boolean>(false);
  const [activatingId, setActivatingId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<ApiError | null>(null);
  const [actionBanner, setActionBanner] = useState<ActionBanner | null>(null);

  const [detailState, setDetailState] = useState<BindingDetailState>({
    open: false,
    loading: false,
    binding: null,
    error: null,
  });

  const requestSeqRef = useRef<number>(0);

  const effectiveReceipts = receipts ?? fetchedReceipts;
  const effectiveResources = resources ?? fetchedResources;

  const usableReceipts = useMemo(
    () =>
      effectiveReceipts.filter(
        (item) => item.receipt_usable && item.receipt_state === "STORED",
      ),
    [effectiveReceipts],
  );

  const resourceById = useMemo(() => {
    const map = new Map<string, ManagedResourceItem>();
    for (const item of effectiveResources) {
      map.set(item.resource_id, item);
    }
    return map;
  }, [effectiveResources]);

  const stagedBindings = useMemo(
    () => bindings.filter((item) => item.binding_state === "STAGED"),
    [bindings],
  );

  const clearStepUpProof = useCallback(() => {
    setStepUpProof(null);
    setStepUpKey((prev) => prev + 1);
  }, []);

  const needReceiptsFallback = receipts === undefined;
  const needResourcesFallback = resources === undefined;

  const loadData = useCallback(async () => {
    if (!tenantId) {
      setBindings([]);
      setLoading(false);
      return;
    }
    const seq = ++requestSeqRef.current;
    setLoading(true);
    setLoadError(null);

    try {
      const bindingsEnv = await listBindings(tenantId);
      if (seq !== requestSeqRef.current) {
        return;
      }
      setBindings(bindingsEnv.result.items);

      if (needReceiptsFallback || needResourcesFallback) {
        const [rcptRes, resRes] = await Promise.allSettled([
          needReceiptsFallback ? readCustodyStatus(tenantId) : Promise.resolve(null),
          needResourcesFallback ? readResources(tenantId) : Promise.resolve(null),
        ]);
        if (seq !== requestSeqRef.current) {
          return;
        }
        if (needReceiptsFallback && rcptRes.status === "fulfilled" && rcptRes.value) {
          setFetchedReceipts(rcptRes.value.result.receipts);
        }
        if (needResourcesFallback && resRes.status === "fulfilled" && resRes.value) {
          setFetchedResources(resRes.value.result.items);
        }
      }
    } catch (err: unknown) {
      if (seq !== requestSeqRef.current) {
        return;
      }
      if (isApiError(err)) {
        setLoadError(err);
      } else {
        setLoadError({ code: "UNKNOWN", retryable: true, unknown: true });
      }
    } finally {
      if (seq === requestSeqRef.current) {
        setLoading(false);
      }
    }
  }, [tenantId, needReceiptsFallback, needResourcesFallback]);

  useEffect(() => {
    setActionError(null);
    setActionBanner(null);
    setDetailState({ open: false, loading: false, binding: null, error: null });
    setStepUpCommandId("CR-01.binding.stage.v1");
    setStepUpTargetBindingId("");
    clearStepUpProof();
  }, [tenantId, clearStepUpProof]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  useEffect(() => {
    if (stagedBindings.length === 0) {
      setStepUpTargetBindingId("");
      return;
    }
    const stillExists = stagedBindings.some(
      (item) => item.binding_id === stepUpTargetBindingId,
    );
    if (!stillExists) {
      setStepUpTargetBindingId(stagedBindings[0].binding_id);
    }
  }, [stagedBindings, stepUpTargetBindingId]);

  const activeIntentTargetId =
    stepUpCommandId === "CR-01.binding.activate.v1" && stepUpTargetBindingId
      ? stepUpTargetBindingId
      : undefined;

  useEffect(() => {
    setStepUpProof(null);
  }, [stepUpCommandId, activeIntentTargetId]);

  useEffect(() => {
    if (usableReceipts.length === 0) {
      setSelectedReceiptId("");
      return;
    }
    const stillExists = usableReceipts.some(
      (item) => item.custody_receipt_id === selectedReceiptId,
    );
    if (!stillExists) {
      const preferred =
        usableReceipts.find((item) => item.purpose === "STAGE") ?? usableReceipts[0];
      setSelectedReceiptId(preferred.custody_receipt_id);
    }
  }, [usableReceipts, selectedReceiptId]);

  useEffect(() => {
    if (effectiveResources.length === 0) {
      setSelectedResourceId("");
      return;
    }
    const stillExists = effectiveResources.some(
      (item) => item.resource_id === selectedResourceId,
    );
    if (!stillExists) {
      const preferred =
        effectiveResources.find(
          (item) =>
            (item.state === "VERIFIED" || item.state === "ACTIVE") &&
            item.can_invite_users === true,
        ) ?? effectiveResources[0];
      setSelectedResourceId(preferred.resource_id);
    }
  }, [effectiveResources, selectedResourceId]);

  const handleStepUpReady = useCallback(
    (payload: StepUpReadyPayload) => {
      setStepUpProof({
        proof: payload,
        commandId: stepUpCommandId,
        targetId: activeIntentTargetId ?? null,
      });
      setActionError(null);
      announce(copy.stepUpActiveHint, "polite");
    },
    [announce, copy.stepUpActiveHint, stepUpCommandId, activeIntentTargetId],
  );

  const handleStageBinding = useCallback(async () => {
    if (
      !tenantId ||
      !selectedReceiptId ||
      !selectedResourceId ||
      !stepUpProof ||
      stepUpProof.commandId !== "CR-01.binding.stage.v1"
    ) {
      return;
    }
    setStaging(true);
    setActionError(null);
    setActionBanner(null);

    try {
      const env = await stageBinding({
        tenant_id: tenantId,
        resource_id: selectedResourceId,
        custody_receipt_id: selectedReceiptId,
        proof_id: stepUpProof.proof.proofId,
      });
      clearStepUpProof();

      setActionBanner({
        kind: "staged",
        bindingId: env.result.binding_id,
        state: env.result.state,
        version: env.result.version,
        operationId: env.result.operation_id,
        correlationId: env.correlation_id,
        botId: env.result.bot_id,
        bindingEpoch: env.result.binding_epoch,
        credentialEpoch: env.result.credential_epoch,
      });
      announce(`${copy.stagedSuccessTitle}: ${env.result.binding_id}`, "polite");

      await loadData();
      if (onBindingChanged) {
        await onBindingChanged();
      }
    } catch (err: unknown) {
      const apiErr: ApiError = isApiError(err)
        ? err
        : { code: "UNKNOWN", retryable: false, unknown: true };
      setActionError(apiErr);
      if (isStepUpErrorCode(apiErr.code)) {
        clearStepUpProof();
      }
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setStaging(false);
    }
  }, [
    tenantId,
    selectedReceiptId,
    selectedResourceId,
    stepUpProof,
    clearStepUpProof,
    announce,
    copy.stagedSuccessTitle,
    loadData,
    onBindingChanged,
    translateErrorCode,
  ]);

  const handleActivateBinding = useCallback(
    async (binding: BotBindingItem) => {
      if (
        !tenantId ||
        !stepUpProof ||
        stepUpProof.commandId !== "CR-01.binding.activate.v1" ||
        stepUpProof.targetId !== binding.binding_id
      ) {
        return;
      }
      setActivatingId(binding.binding_id);
      setActionError(null);
      setActionBanner(null);

      const linkedResource = resourceById.get(binding.primary_resource_id);
      const verificationId = linkedResource?.evidence_id ?? "ev-unverified-resource";

      try {
        const env = await activateBinding({
          tenant_id: tenantId,
          binding_id: binding.binding_id,
          verification_id: verificationId,
          expected_version: binding.version,
          proof_id: stepUpProof.proof.proofId,
        });
        clearStepUpProof();

        setActionBanner({
          kind: "activated",
          bindingId: env.result.binding_id,
          state: env.result.state,
          version: env.result.version,
          operationId: env.result.operation_id,
          correlationId: env.correlation_id,
        });
        announce(`${copy.activatedSuccessTitle}: ${env.result.binding_id}`, "polite");

        await loadData();
        if (onBindingChanged) {
          await onBindingChanged();
        }
      } catch (err: unknown) {
        const apiErr: ApiError = isApiError(err)
          ? err
          : { code: "UNKNOWN", retryable: false, unknown: true };
        setActionError(apiErr);
        if (isStepUpErrorCode(apiErr.code)) {
          clearStepUpProof();
        }
        announce(translateErrorCode(apiErr.code), "assertive");
      } finally {
        setActivatingId(null);
      }
    },
    [
      tenantId,
      stepUpProof,
      resourceById,
      clearStepUpProof,
      announce,
      copy.activatedSuccessTitle,
      loadData,
      onBindingChanged,
      translateErrorCode,
    ],
  );

  const handleInspectBinding = useCallback(
    async (bindingId: string) => {
      if (!tenantId) {
        return;
      }
      setDetailState({ open: true, loading: true, binding: null, error: null });
      try {
        const env = await readBinding(tenantId, bindingId);
        setDetailState({
          open: true,
          loading: false,
          binding: env.result,
          error: null,
        });
      } catch (err: unknown) {
        const apiErr: ApiError = isApiError(err)
          ? err
          : { code: "UNKNOWN", retryable: true, unknown: true };
        setDetailState({
          open: true,
          loading: false,
          binding: null,
          error: apiErr,
        });
      }
    },
    [tenantId],
  );

  const isMutating = staging || activatingId !== null;
  const stageProofReady =
    stepUpProof !== null && stepUpProof.commandId === "CR-01.binding.stage.v1";
  const scopeSelector = useMemo(
    () => ({ kind: "TENANT" as const, tenant_id: tenantId }),
    [tenantId],
  );

  const resolveActionErrorDetail = (err: ApiError): string | undefined => {
    if (err.code === "FORBIDDEN" || err.httpStatus === 403) {
      return copy.forbiddenDetail;
    }
    if (
      err.code === "INVALID_STATE" ||
      err.code === "VERSION_CONFLICT" ||
      err.httpStatus === 409
    ) {
      return copy.conflictActivateDetail;
    }
    return undefined;
  };

  return (
    <section
      className="stack-md"
      data-testid="binding-panel"
      aria-labelledby="binding-panel-heading"
    >
      <header className="card stack-sm">
        <div className="row-between">
          <div className="stack-xs">
            <h2 id="binding-panel-heading" style={{ margin: 0, fontSize: "1.125rem" }}>
              {copy.title}
            </h2>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="binding-refresh-btn"
            disabled={loading || isMutating}
            onClick={() => void loadData()}
          >
            {copy.refreshBtn}
          </button>
        </div>
      </header>

      {actionBanner && (
        <div
          className="card state-panel state-panel--ok stack-xs"
          role="status"
          aria-live="polite"
          data-testid="binding-action-success"
        >
          <div className="row-between">
            <strong className="text-sm">
              {actionBanner.kind === "staged"
                ? copy.stagedSuccessTitle
                : copy.activatedSuccessTitle}
            </strong>
            <StatusBadge
              tone={bindingStateTone(actionBanner.state)}
              label={copy.bindingStates[actionBanner.state] ?? actionBanner.state}
            />
          </div>
          <dl className="status-dl">
            <div className="status-dl-row">
              <dt>{copy.fieldBindingId}</dt>
              <dd>
                <code className="mono-id">{actionBanner.bindingId}</code>
              </dd>
            </div>
            {actionBanner.botId && (
              <div className="status-dl-row">
                <dt>{copy.fieldBotId}</dt>
                <dd>
                  <code className="mono-id">{actionBanner.botId}</code>
                </dd>
              </div>
            )}
            <div className="status-dl-row">
              <dt>{copy.fieldVersion}</dt>
              <dd>v{actionBanner.version}</dd>
            </div>
            {typeof actionBanner.bindingEpoch === "number" && (
              <div className="status-dl-row">
                <dt>{copy.fieldBindingEpoch}</dt>
                <dd>{actionBanner.bindingEpoch}</dd>
              </div>
            )}
            {typeof actionBanner.credentialEpoch === "number" && (
              <div className="status-dl-row">
                <dt>{copy.fieldCredentialEpoch}</dt>
                <dd>{actionBanner.credentialEpoch}</dd>
              </div>
            )}
            <div className="status-dl-row">
              <dt>{copy.fieldOperationId}</dt>
              <dd>
                <code className="mono-id">{actionBanner.operationId}</code>
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldCorrelationId}</dt>
              <dd>
                <code className="mono-id">{actionBanner.correlationId}</code>
              </dd>
            </div>
          </dl>
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.stepUpConsumedNotice}
          </p>
        </div>
      )}

      {actionError && (
        actionError.offline || actionError.code === "NETWORK_OFFLINE" ? (
          <OfflineLimitedBanner onRetry={() => void loadData()} />
        ) : actionError.unknown || actionError.code === "UNKNOWN" ? (
          <UnknownOutcomeBanner
            correlationId={actionError.correlation_id}
            onCheckState={() => void loadData()}
          />
        ) : (
          <ErrorState
            testId="binding-action-error"
            code={actionError.code}
            detail={resolveActionErrorDetail(actionError)}
            correlationId={actionError.correlation_id}
            retryable={false}
          />
        )
      )}

      <section
        className="card stack-sm"
        data-testid="binding-stage-section"
        aria-labelledby="binding-stage-heading"
      >
        <h3 id="binding-stage-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
          {copy.stageSectionTitle}
        </h3>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.stageSectionHint}
        </p>

        <div className="stack-sm">
          <div>
            <label htmlFor="binding-receipt-select" className="field-label">
              {copy.receiptSelectLabel}
            </label>
            <select
              id="binding-receipt-select"
              className="field-select"
              data-testid="binding-receipt-select"
              value={selectedReceiptId}
              disabled={isMutating || usableReceipts.length === 0}
              onChange={(ev) => setSelectedReceiptId(ev.target.value)}
            >
              {usableReceipts.length === 0 ? (
                <option value="">{copy.receiptEmptyOption}</option>
              ) : (
                usableReceipts.map((rcpt) => (
                  <option key={rcpt.custody_receipt_id} value={rcpt.custody_receipt_id}>
                    {`${rcpt.custody_receipt_id} (${rcpt.bot_id} · ${rcpt.purpose} · v${rcpt.credential_version})`}
                  </option>
                ))
              )}
            </select>
            {usableReceipts.length === 0 && (
              <p className="text-xs text-muted" style={{ margin: "4px 0 0" }}>
                {copy.noUsableReceipts}
              </p>
            )}
          </div>

          <div>
            <label htmlFor="binding-resource-select" className="field-label">
              {copy.resourceSelectLabel}
            </label>
            <select
              id="binding-resource-select"
              className="field-select"
              data-testid="binding-resource-select"
              value={selectedResourceId}
              disabled={isMutating || effectiveResources.length === 0}
              onChange={(ev) => setSelectedResourceId(ev.target.value)}
            >
              {effectiveResources.length === 0 ? (
                <option value="">{copy.resourceEmptyOption}</option>
              ) : (
                effectiveResources.map((res) => (
                  <option key={res.resource_id} value={res.resource_id}>
                    {`${res.name} (${res.resource_id} · ${res.state}${
                      res.provider_chat_id ? ` · ${res.provider_chat_id}` : ""
                    })`}
                  </option>
                ))
              )}
            </select>
            {effectiveResources.length === 0 && (
              <p className="text-xs text-muted" style={{ margin: "4px 0 0" }}>
                {copy.noResources}
              </p>
            )}
          </div>

          <div className="stack-xs">
            <div>
              <label htmlFor="binding-stepup-action-select" className="field-label">
                {copy.stepUpActionLabel}
              </label>
              <select
                id="binding-stepup-action-select"
                className="field-select"
                data-testid="binding-stepup-action-select"
                value={stepUpCommandId}
                disabled={isMutating}
                onChange={(ev) =>
                  setStepUpCommandId(ev.target.value as BindingStepUpCommandId)
                }
              >
                <option value="CR-01.binding.stage.v1">
                  {copy.stepUpActionStageOption}
                </option>
                <option value="CR-01.binding.activate.v1">
                  {copy.stepUpActionActivateOption}
                </option>
              </select>
            </div>

            {stepUpCommandId === "CR-01.binding.activate.v1" && (
              <div>
                <label htmlFor="binding-stepup-target-select" className="field-label">
                  {copy.stepUpTargetLabel}
                </label>
                <select
                  id="binding-stepup-target-select"
                  className="field-select"
                  data-testid="binding-stepup-target-select"
                  value={stepUpTargetBindingId}
                  disabled={isMutating || stagedBindings.length === 0}
                  onChange={(ev) => setStepUpTargetBindingId(ev.target.value)}
                >
                  {stagedBindings.length === 0 ? (
                    <option value="">{copy.stepUpTargetEmptyOption}</option>
                  ) : (
                    stagedBindings.map((item) => (
                      <option key={item.binding_id} value={item.binding_id}>
                        {`${item.binding_id} (${item.bot_id} · v${item.version})`}
                      </option>
                    ))
                  )}
                </select>
                {stagedBindings.length === 0 && (
                  <p className="text-xs text-muted" style={{ margin: "4px 0 0" }}>
                    {copy.stepUpNoStagedTargets}
                  </p>
                )}
              </div>
            )}
          </div>

          <StepUpPanel
            key={stepUpKey}
            scope={scopeSelector}
            intentCommandId={stepUpCommandId}
            intentTargetId={activeIntentTargetId}
            testIdPrefix="binding-stepup"
            disabled={
              isMutating ||
              (stepUpCommandId === "CR-01.binding.activate.v1" && !stepUpTargetBindingId)
            }
            onReady={handleStepUpReady}
          />

          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {stepUpProof ? copy.stepUpActiveHint : copy.stepUpRequiredHint}
          </p>

          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="binding-stage-btn"
              disabled={
                isMutating ||
                !selectedReceiptId ||
                !selectedResourceId ||
                !stageProofReady
              }
              onClick={() => void handleStageBinding()}
            >
              {staging ? copy.stagingBtn : copy.stageBtn}
            </button>
          </div>
        </div>
      </section>

      <section
        className="card stack-sm"
        data-testid="binding-list"
        aria-labelledby="binding-list-heading"
      >
        <div className="row-between">
          <h3 id="binding-list-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
            {copy.listSectionTitle}
          </h3>
          <StatusBadge
            tone={bindings.length > 0 ? "info" : "neutral"}
            label={String(bindings.length)}
            testId="binding-list-count"
          />
        </div>

        {loading ? (
          <LoadingState compact message={copy.loadingList} />
        ) : loadError ? (
          loadError.offline || loadError.code === "NETWORK_OFFLINE" ? (
            <OfflineLimitedBanner onRetry={() => void loadData()} />
          ) : (
            <ErrorState
              testId="binding-load-error"
              code={loadError.code}
              detail={
                loadError.code === "FORBIDDEN" || loadError.httpStatus === 403
                  ? copy.forbiddenDetail
                  : undefined
              }
              correlationId={loadError.correlation_id}
              retryable={loadError.retryable}
              onRetry={() => void loadData()}
            />
          )
        ) : bindings.length === 0 ? (
          <EmptyState
            testId="binding-list-empty"
            title={copy.listEmptyTitle}
            message={copy.listEmptyMessage}
          />
        ) : (
          <div className="stack-sm">
            {bindings.map((binding) => {
              const linkedResource = resourceById.get(binding.primary_resource_id);
              const isStaged = binding.binding_state === "STAGED";
              const isActivatingThis = activatingId === binding.binding_id;
              const activateProofReady =
                stepUpProof !== null &&
                stepUpProof.commandId === "CR-01.binding.activate.v1" &&
                stepUpProof.targetId === binding.binding_id;
              const resourceVerified =
                linkedResource !== undefined &&
                (linkedResource.state === "VERIFIED" || linkedResource.state === "ACTIVE") &&
                linkedResource.can_invite_users === true &&
                Boolean(linkedResource.evidence_id);

              return (
                <article
                  key={binding.binding_id}
                  className="card-subtle stack-sm"
                  data-testid={`binding-card-${binding.binding_id}`}
                >
                  <div className="row-between">
                    <div className="stack-xs">
                      <strong className="text-sm">{binding.bot_id}</strong>
                      <code className="mono-id">{binding.binding_id}</code>
                    </div>
                    <div className="row-wrap">
                      <StatusBadge
                        tone={bindingStateTone(binding.binding_state)}
                        label={
                          copy.bindingStates[binding.binding_state] ?? binding.binding_state
                        }
                        testId={`binding-state-badge-${binding.binding_id}`}
                      />
                      <StatusBadge
                        tone={externalStateTone(binding.external_state)}
                        label={
                          copy.externalStates[binding.external_state] ??
                          binding.external_state
                        }
                        testId={`binding-external-badge-${binding.binding_id}`}
                      />
                    </div>
                  </div>

                  <dl className="status-dl">
                    <div className="status-dl-row">
                      <dt>{copy.fieldProjectId}</dt>
                      <dd>
                        <code className="mono-id">{binding.project_id}</code>
                      </dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.fieldPrimaryResource}</dt>
                      <dd>
                        <code className="mono-id">{binding.primary_resource_id}</code>
                      </dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.fieldBindingEpoch}</dt>
                      <dd>{binding.binding_epoch}</dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.fieldCredentialEpoch}</dt>
                      <dd>{binding.credential_epoch}</dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.fieldVersion}</dt>
                      <dd>v{binding.version}</dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.fieldVerificationStatus}</dt>
                      <dd>
                        <StatusBadge
                          tone={verificationTone(binding, linkedResource)}
                          label={verificationLabel(binding, linkedResource, copy)}
                        />
                      </dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.fieldCheckedAt}</dt>
                      <dd>
                        {binding.checked_at
                          ? formatUtcDateTime(binding.checked_at)
                          : copy.notCheckedLabel}
                      </dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.fieldExternalState}</dt>
                      <dd>
                        {copy.externalStates[binding.external_state] ??
                          binding.external_state}
                      </dd>
                    </div>
                  </dl>

                  {isStaged && (
                    <p className="text-xs text-muted" style={{ margin: 0 }}>
                      {resourceVerified
                        ? copy.verifiedReadyHint
                        : copy.unverifiedActivateHint}
                    </p>
                  )}

                  <div className="row-wrap">
                    {isStaged && (
                      <button
                        type="button"
                        className="btn btn-primary touch-target"
                        data-testid={`binding-activate-btn-${binding.binding_id}`}
                        disabled={isMutating || !activateProofReady}
                        onClick={() => void handleActivateBinding(binding)}
                      >
                        {isActivatingThis ? copy.activatingBtn : copy.activateBtn}
                      </button>
                    )}
                    <button
                      type="button"
                      className="btn btn-secondary touch-target"
                      data-testid={`binding-inspect-btn-${binding.binding_id}`}
                      disabled={detailState.loading}
                      onClick={() => void handleInspectBinding(binding.binding_id)}
                    >
                      {copy.inspectBtn}
                    </button>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </section>

      <SafeDialog
        open={detailState.open}
        title={copy.detailDialogTitle}
        onClose={() =>
          setDetailState({ open: false, loading: false, binding: null, error: null })
        }
        testId="binding-detail-dialog"
        footer={
          <button
            type="button"
            className="btn btn-secondary touch-target"
            onClick={() =>
              setDetailState({ open: false, loading: false, binding: null, error: null })
            }
          >
            {copy.closeBtn}
          </button>
        }
      >
        {detailState.loading ? (
          <LoadingState compact />
        ) : detailState.error ? (
          <ErrorState
            code={detailState.error.code}
            correlationId={detailState.error.correlation_id}
            retryable={false}
          />
        ) : detailState.binding ? (
          <dl className="status-dl">
            <div className="status-dl-row">
              <dt>{copy.fieldBindingId}</dt>
              <dd>
                <code className="mono-id">{detailState.binding.binding_id}</code>
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldProjectId}</dt>
              <dd>
                <code className="mono-id">{detailState.binding.project_id}</code>
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldBotId}</dt>
              <dd>
                <code className="mono-id">{detailState.binding.bot_id}</code>
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldPrimaryResource}</dt>
              <dd>
                <code className="mono-id">{detailState.binding.primary_resource_id}</code>
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldCustodyReceipt}</dt>
              <dd>
                <code className="mono-id">{detailState.binding.custody_receipt_id}</code>
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldBindingEpoch}</dt>
              <dd>{detailState.binding.binding_epoch}</dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldCredentialEpoch}</dt>
              <dd>{detailState.binding.credential_epoch}</dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldVersion}</dt>
              <dd>v{detailState.binding.version}</dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldRights}</dt>
              <dd>
                {detailState.binding.rights.length > 0
                  ? detailState.binding.rights.join(", ")
                  : copy.noneLabel}
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldGuardCapable}</dt>
              <dd>{detailState.binding.guard_capable ? copy.yesLabel : copy.noLabel}</dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldGuardAssigned}</dt>
              <dd>{detailState.binding.guard_assigned ? copy.yesLabel : copy.noLabel}</dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldCheckedAt}</dt>
              <dd>
                {detailState.binding.checked_at
                  ? formatUtcDateTime(detailState.binding.checked_at)
                  : copy.notCheckedLabel}
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.fieldExternalState}</dt>
              <dd>
                <StatusBadge
                  tone={externalStateTone(detailState.binding.external_state)}
                  label={
                    copy.externalStates[detailState.binding.external_state] ??
                    detailState.binding.external_state
                  }
                />
              </dd>
            </div>
          </dl>
        ) : null}
      </SafeDialog>
    </section>
  );
}

export default BotBindingPanel;
