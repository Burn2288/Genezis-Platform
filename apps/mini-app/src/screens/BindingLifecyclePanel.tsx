import { useCallback, useEffect, useId, useMemo, useState } from "react";
import { isApiError, newIdempotencyKey } from "../api/client";
import {
  disconnectBinding,
  listBindings,
  readCustodyStatus,
  rotateBinding,
  transferBinding,
} from "../api/management";
import type {
  ApiError,
  BindingDisconnectResult,
  BindingRotateResult,
  BindingTransferResult,
  BotBindingItem,
  CustodyReceiptStatusItem,
  HomeProjectSummary,
  ScopeSelector,
} from "../api/types";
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
import { useI18n } from "../i18n";

export interface BindingLifecyclePanelProps {
  readonly tenantId: string;
  readonly bindings?: readonly BotBindingItem[];
  readonly receipts?: readonly CustodyReceiptStatusItem[];
  readonly availableProjects?: readonly HomeProjectSummary[];
  readonly onLifecycleChanged?: () => Promise<void> | void;
}

type LifecycleActionKind = "ROTATE" | "TRANSFER" | "DISCONNECT";

interface RotateOutcome {
  readonly result: BindingRotateResult;
  readonly preservedBotId: string;
  readonly correlationId: string;
}

interface TransferOutcome {
  readonly result: BindingTransferResult;
  readonly sourceBindingId: string;
  readonly correlationId: string;
}

interface DisconnectOutcome {
  readonly result: BindingDisconnectResult;
  readonly correlationId: string;
}

interface LifecycleCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly refreshingBtn: string;
  readonly loadingLabel: string;
  readonly emptyTitle: string;
  readonly emptyMessage: string;
  readonly bindingSelectLabel: string;
  readonly summaryTitle: string;
  readonly bindingIdLabel: string;
  readonly botIdLabel: string;
  readonly resourceIdLabel: string;
  readonly stateLabel: string;
  readonly bindingEpochLabel: string;
  readonly credentialEpochLabel: string;
  readonly versionLabel: string;
  readonly checkedAtLabel: string;
  readonly externalStateLabel: string;
  readonly externalConfirmed: string;
  readonly externalUnknown: string;
  readonly externalUnverified: string;
  readonly externalUnknownHint: string;
  readonly stateActive: string;
  readonly stateStaged: string;
  readonly stateDisabled: string;
  readonly rotateTitle: string;
  readonly rotateDescription: string;
  readonly rotateReceiptLabel: string;
  readonly rotateReceiptEmptyOption: string;
  readonly rotateReceiptHint: string;
  readonly rotateRequiresActiveHint: string;
  readonly rotateSubmitBtn: string;
  readonly rotateBusyBtn: string;
  readonly rotateSuccessTitle: string;
  readonly rotateSuccessBody: string;
  readonly transferTitle: string;
  readonly transferDescription: string;
  readonly transferTargetLabel: string;
  readonly transferTargetEmptyOption: string;
  readonly transferNoTargetHint: string;
  readonly transferRequiresActiveHint: string;
  readonly transferApprovalRequiredHint: string;
  readonly transferSubmitBtn: string;
  readonly transferBusyBtn: string;
  readonly transferSuccessTitle: string;
  readonly transferSuccessBody: string;
  readonly disconnectTitle: string;
  readonly disconnectDescription: string;
  readonly disconnectOpenBtn: string;
  readonly disconnectAlreadyDisabledHint: string;
  readonly disconnectDialogTitle: string;
  readonly disconnectDialogDescription: string;
  readonly disconnectWarningLocal: string;
  readonly disconnectWarningExternal: string;
  readonly disconnectCancelBtn: string;
  readonly disconnectConfirmBtn: string;
  readonly disconnectBusyBtn: string;
  readonly disconnectSuccessTitle: string;
  readonly disconnectSuccessBody: string;
  readonly operationIdLabel: string;
  readonly correlationIdLabel: string;
  readonly sourceStateLabel: string;
  readonly sourceVersionLabel: string;
  readonly targetProjectLabel: string;
  readonly targetBindingIdLabel: string;
  readonly targetStateLabel: string;
  readonly proofReadyBadge: string;
  readonly approvalReadyBadge: string;
  readonly opLabelRotate: string;
  readonly opLabelTransfer: string;
  readonly opLabelDisconnect: string;
  readonly fieldErrorPrefix: string;
}

const COPY: Record<"ru" | "en", LifecycleCopy> = {
  ru: {
    title: "Управление ботом",
    subtitle:
      "Выберите привязку для замены токена, переноса или отключения.",
    refreshBtn: "Обновить состояние",
    refreshingBtn: "Обновление…",
    loadingLabel: "Загрузка привязок и квитанций…",
    emptyTitle: "Нет привязок бота",
    emptyMessage:
      "Для этого проекта ещё не создана привязка бота. Выполните подготовку и активацию привязки перед операциями жизненного цикла.",
    bindingSelectLabel: "Выберите привязку бота",
    summaryTitle: "Текущая привязка",
    bindingIdLabel: "ID привязки",
    botIdLabel: "ID бота",
    resourceIdLabel: "Основной ресурс",
    stateLabel: "Локальное состояние",
    bindingEpochLabel: "Эпоха привязки",
    credentialEpochLabel: "Эпоха учётных данных",
    versionLabel: "Версия",
    checkedAtLabel: "Последняя проверка",
    externalStateLabel: "Внешнее состояние",
    externalConfirmed: "Внешнее состояние: ПОДТВЕРЖДЕНО",
    externalUnknown: "Состояние в Telegram неизвестно",
    externalUnverified: "Внешнее состояние: НЕ ПРОВЕРЕНО",
    externalUnknownHint:
      "Сервер честно фиксирует внешнее состояние как UNKNOWN: ранее отправленные внешние действия в Telegram не считаются отменёнными или подтверждёнными без отдельной проверки.",
    stateActive: "АКТИВНА (ACTIVE)",
    stateStaged: "Подготовлена",
    stateDisabled: "ОТКЛЮЧЕНА (DISABLED)",
    rotateTitle: "Замена токена",
    rotateDescription:
      "Выберите квитанцию замены для того же бота. Токен повторно вводить не нужно.",
    rotateReceiptLabel: "Квитанция для замены токена",
    rotateReceiptEmptyOption: "Нет доступных квитанций ROTATE",
    rotateReceiptHint:
      "Сначала передайте новый токен для замены в настройках бота.",
    rotateRequiresActiveHint: "Ротация доступна только для привязки в состоянии ACTIVE.",
    rotateSubmitBtn: "Выполнить ротацию",
    rotateBusyBtn: "Выполняется ротация…",
    rotateSuccessTitle: "Ротация учётных данных подтверждена",
    rotateSuccessBody:
      "Токен обновлён. Бот остался подключённым.",
    transferTitle: "Перенос в другой проект",
    transferDescription:
      "Перенос отключит бота в исходном проекте. Нужны ваше подтверждение и независимое согласование.",
    transferTargetLabel: "Целевой проект",
    transferTargetEmptyOption: "Нет доступных целевых проектов",
    transferNoTargetHint:
      "Для переноса нужен хотя бы один другой доступный проект, отличный от текущего.",
    transferRequiresActiveHint: "Перенос доступен только для привязки в состоянии ACTIVE.",
    transferApprovalRequiredHint:
      "Кнопка станет доступна после обоих подтверждений.",
    transferSubmitBtn: "Перенести привязку",
    transferBusyBtn: "Выполняется перенос…",
    transferSuccessTitle: "Перенос привязки выполнен",
    transferSuccessBody:
      "Исходная привязка переведена в состояние TRANSFERRED (локально DISABLED); целевой проект получил единственную ACTIVE-привязку; внешнее состояние остаётся UNKNOWN.",
    disconnectTitle: "Отключение привязки",
    disconnectDescription:
      "Отзывает локальные полномочия привязки в текущем проекте. Ранее отправленные внешние эффекты не отменяются задним числом.",
    disconnectOpenBtn: "Отключить привязку…",
    disconnectAlreadyDisabledHint: "Выбранная привязка уже находится в состоянии DISABLED.",
    disconnectDialogTitle: "Подтвердите отключение привязки",
    disconnectDialogDescription:
      "После подтверждения бот перестанет обслуживать проект.",
    disconnectWarningLocal:
      "Локальные полномочия привязки в этом проекте будут немедленно отключены (DISABLED).",
    disconnectWarningExternal:
      "Любые ранее отправленные внешние действия остаются в состоянии UNKNOWN — отключение НЕ утверждает, что внешние изменения отменены.",
    disconnectCancelBtn: "Отмена",
    disconnectConfirmBtn: "Подтвердить отключение",
    disconnectBusyBtn: "Отключение…",
    disconnectSuccessTitle: "Привязка отключена",
    disconnectSuccessBody:
      "Локальная привязка переведена в DISABLED; внешнее состояние честно сохранено как UNKNOWN.",
    operationIdLabel: "ID операции",
    correlationIdLabel: "ID корреляции",
    sourceStateLabel: "Состояние исходной привязки",
    sourceVersionLabel: "Версия исходной привязки",
    targetProjectLabel: "Целевой проект",
    targetBindingIdLabel: "ID новой привязки",
    targetStateLabel: "Состояние целевой привязки",
    proofReadyBadge: "Подтверждение получено",
    approvalReadyBadge: "Двойное подтверждение получено",
    opLabelRotate: "Ротация учётных данных привязки",
    opLabelTransfer: "Перенос привязки бота",
    opLabelDisconnect: "Отключение привязки бота",
    fieldErrorPrefix: "Ошибка поля",
  },
  en: {
    title: "Bot Binding Lifecycle",
    subtitle:
      "Rotate credentials using a custody receipt, transfer exclusivity to another project with dual approval, or disconnect the binding.",
    refreshBtn: "Refresh state",
    refreshingBtn: "Refreshing…",
    loadingLabel: "Loading bot bindings and custody receipts…",
    emptyTitle: "No bot bindings",
    emptyMessage:
      "This project does not have any bot bindings yet. Stage and activate a binding before running lifecycle operations.",
    bindingSelectLabel: "Select bot binding",
    summaryTitle: "Selected Binding",
    bindingIdLabel: "Binding ID",
    botIdLabel: "Bot ID",
    resourceIdLabel: "Primary resource",
    stateLabel: "Local state",
    bindingEpochLabel: "Binding epoch",
    credentialEpochLabel: "Credential epoch",
    versionLabel: "Version",
    checkedAtLabel: "Last checked",
    externalStateLabel: "External state",
    externalConfirmed: "External state: CONFIRMED",
    externalUnknown: "External state: UNKNOWN",
    externalUnverified: "External state: UNVERIFIED",
    externalUnknownHint:
      "The server honestly reports external state as UNKNOWN: previously dispatched external Telegram effects are not assumed cancelled or confirmed.",
    stateActive: "ACTIVE",
    stateStaged: "Prepared",
    stateDisabled: "DISABLED",
    rotateTitle: "Rotate Credentials (ROTATE)",
    rotateDescription:
      "Advances credential_epoch while keeping bot_id and ACTIVE state intact. Never accepts raw bot tokens — select a usable ROTATE custody receipt.",
    rotateReceiptLabel: "Token replacement receipt",
    rotateReceiptEmptyOption: "No usable ROTATE receipts available",
    rotateReceiptHint:
      "Check the token replacement receipt in the bot token section first.",
    rotateRequiresActiveHint: "Credential rotation is only available for an ACTIVE binding.",
    rotateSubmitBtn: "Rotate credentials",
    rotateBusyBtn: "Rotating…",
    rotateSuccessTitle: "Credential rotation confirmed",
    rotateSuccessBody:
      "Binding remains ACTIVE with the same bot_id and incremented credential_epoch; no secret material is displayed.",
    transferTitle: "Transfer Binding to Another Project (TRANSFER)",
    transferDescription:
      "Moves exclusive ACTIVE binding ownership to the chosen target project. Requires both a single-use Step-Up proof and an independent second approver (dual approval).",
    transferTargetLabel: "Target project",
    transferTargetEmptyOption: "No eligible target projects",
    transferNoTargetHint:
      "Transfer requires at least one other accessible project different from the current project.",
    transferRequiresActiveHint: "Transfer is only available for an ACTIVE binding.",
    transferApprovalRequiredHint:
      "Transfer stays disabled until both Step-Up proof and an approved independent approval_id are verified.",
    transferSubmitBtn: "Transfer binding",
    transferBusyBtn: "Transferring…",
    transferSuccessTitle: "Binding transfer confirmed",
    transferSuccessBody:
      "Source binding transitioned to TRANSFERRED (locally DISABLED); target project now holds the exclusive ACTIVE binding; external state remains UNKNOWN.",
    disconnectTitle: "Disconnect Binding (DISCONNECT)",
    disconnectDescription:
      "Revokes local binding authority in this project. Previously dispatched external effects are not falsely marked cancelled.",
    disconnectOpenBtn: "Disconnect binding…",
    disconnectAlreadyDisabledHint: "The selected binding is already DISABLED.",
    disconnectDialogTitle: "Confirm Binding Disconnect",
    disconnectDialogDescription:
      "This action disables local binding authority after fresh server Step-Up verification.",
    disconnectWarningLocal:
      "Local binding authority in this project will immediately transition to DISABLED.",
    disconnectWarningExternal:
      "Any previously dispatched external effects remain UNKNOWN — disconnecting does NOT claim remote cancellation.",
    disconnectCancelBtn: "Cancel",
    disconnectConfirmBtn: "Confirm disconnect",
    disconnectBusyBtn: "Disconnecting…",
    disconnectSuccessTitle: "Binding disconnected",
    disconnectSuccessBody:
      "Local binding is now DISABLED; external state is honestly preserved as UNKNOWN.",
    operationIdLabel: "Operation ID",
    correlationIdLabel: "Correlation ID",
    sourceStateLabel: "Source local state",
    sourceVersionLabel: "Source version",
    targetProjectLabel: "Target project",
    targetBindingIdLabel: "Target binding ID",
    targetStateLabel: "Target state",
    proofReadyBadge: "Single-use Step-Up ready",
    approvalReadyBadge: "Dual approval verified",
    opLabelRotate: "Rotate bot binding credentials",
    opLabelTransfer: "Transfer bot binding",
    opLabelDisconnect: "Disconnect bot binding",
    fieldErrorPrefix: "Field error",
  },
};

function pickDefaultBindingId(items: readonly BotBindingItem[]): string {
  const active = items.find((item) => item.binding_state === "ACTIVE");
  return active?.binding_id ?? items[0]?.binding_id ?? "";
}

function bindingStateMeta(
  state: string,
  copy: LifecycleCopy,
): { tone: StatusTone; label: string } {
  switch (state.toUpperCase()) {
    case "ACTIVE":
      return { tone: "ok", label: copy.stateActive };
    case "STAGED":
      return { tone: "info", label: copy.stateStaged };
    case "DISABLED":
      return { tone: "danger", label: copy.stateDisabled };
    default:
      return { tone: "neutral", label: state };
  }
}

function externalStateLabel(state: string, copy: LifecycleCopy): string {
  switch (state.toUpperCase()) {
    case "CONFIRMED":
      return copy.externalConfirmed;
    case "UNVERIFIED":
      return copy.externalUnverified;
    case "UNKNOWN":
    default:
      return copy.externalUnknown;
  }
}

function formatFieldErrors(err: ApiError, prefix: string): string | undefined {
  if (!err.field_errors || err.field_errors.length === 0) {
    return undefined;
  }
  return err.field_errors
    .map((fe) => `${prefix} (${fe.field}): ${fe.reason}`)
    .join("; ");
}

/**
 * DEV-26 S7: Binding Lifecycle Panel (`FC-BYOB-ROTATE`, `FC-BYOB-TRANSFER`, `FC-BYOB-DISCONNECT`).
 *
 * Security & correctness invariants:
 * - Rotation strictly selects a server-minted usable `ROTATE` custody receipt (never raw bot tokens).
 * - Transfer enforces `requireApproval={true}` and never bypasses `approval_ids`.
 * - Disconnect uses `SafeDialog` confirmation and honestly preserves `external_state: "UNKNOWN"`.
 * - Single-use Step-Up proofs & approval references are cleared after every mutation attempt and
 *   on binding/tenant change; zero secrets or proofs are persisted to browser storage or URLs.
 */
export function BindingLifecyclePanel({
  tenantId,
  bindings: bindingsProp,
  receipts: receiptsProp,
  availableProjects = [],
  onLifecycleChanged,
}: BindingLifecyclePanelProps) {
  const { locale, formatUtcDateTime } = useI18n();
  const copy = COPY[locale];

  const bindingSelectId = useId();
  const rotateSelectId = useId();
  const transferSelectId = useId();

  const [bindings, setBindings] = useState<readonly BotBindingItem[]>(bindingsProp ?? []);
  const [receipts, setReceipts] = useState<readonly CustodyReceiptStatusItem[]>(receiptsProp ?? []);
  const [loading, setLoading] = useState<boolean>(
    bindingsProp === undefined || receiptsProp === undefined,
  );
  const [refreshing, setRefreshing] = useState<boolean>(false);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  const [selectedBindingId, setSelectedBindingId] = useState<string>(() =>
    pickDefaultBindingId(bindingsProp ?? []),
  );
  const [selectedRotateReceiptId, setSelectedRotateReceiptId] = useState<string>("");
  const [targetTenantId, setTargetTenantId] = useState<string>("");

  const [rotateProof, setRotateProof] = useState<StepUpReadyPayload | null>(null);
  const [transferProof, setTransferProof] = useState<StepUpReadyPayload | null>(null);
  const [disconnectProof, setDisconnectProof] = useState<StepUpReadyPayload | null>(null);

  const [rotateStepKey, setRotateStepKey] = useState<number>(0);
  const [transferStepKey, setTransferStepKey] = useState<number>(0);
  const [disconnectStepKey, setDisconnectStepKey] = useState<number>(0);

  const [disconnectDialogOpen, setDisconnectDialogOpen] = useState<boolean>(false);
  const [actionView, viewAction] = useState<LifecycleActionKind>();
  const [busyAction, setBusyAction] = useState<LifecycleActionKind | null>(null);

  const [actionError, setActionError] = useState<{
    readonly action: LifecycleActionKind;
    readonly error: ApiError;
  } | null>(null);

  const [rotateOutcome, setRotateOutcome] = useState<RotateOutcome | null>(null);
  const [transferOutcome, setTransferOutcome] = useState<TransferOutcome | null>(null);
  const [disconnectOutcome, setDisconnectOutcome] = useState<DisconnectOutcome | null>(null);

  const scope = useMemo<ScopeSelector>(
    () => ({ kind: "TENANT", tenant_id: tenantId }),
    [tenantId],
  );

  const resetAllStepUp = useCallback(() => {
    setRotateProof(null);
    setTransferProof(null);
    setDisconnectProof(null);
    setRotateStepKey((k) => k + 1);
    setTransferStepKey((k) => k + 1);
    setDisconnectStepKey((k) => k + 1);
  }, []);

  const fetchLifecycleData = useCallback(
    async (initialLoad: boolean) => {
      if (!tenantId) {
        return;
      }
      if (initialLoad) {
        setLoading(true);
      } else {
        setRefreshing(true);
      }
      setLoadError(null);
      try {
        const [bindingsEnv, custodyEnv] = await Promise.all([
          listBindings(tenantId),
          readCustodyStatus(tenantId),
        ]);
        setBindings(bindingsEnv.result.items);
        setReceipts(custodyEnv.result.receipts);
      } catch (err: unknown) {
        if (isApiError(err)) {
          setLoadError(err);
        } else {
          setLoadError({
            code: "UNKNOWN",
            correlation_id: null,
            retryable: false,
            httpStatus: 0,
            offline: false,
            unknown: true,
          });
        }
      } finally {
        setLoading(false);
        setRefreshing(false);
      }
    },
    [tenantId],
  );

  // Sync authoritative parent props when supplied.
  useEffect(() => {
    if (bindingsProp !== undefined) {
      setBindings(bindingsProp);
    }
  }, [bindingsProp]);

  useEffect(() => {
    if (receiptsProp !== undefined) {
      setReceipts(receiptsProp);
    }
  }, [receiptsProp]);

  const needsSelfLoad = bindingsProp === undefined || receiptsProp === undefined;

  // Load directly when either prop is omitted.
  useEffect(() => {
    if (needsSelfLoad) {
      void fetchLifecycleData(true);
    } else {
      setLoading(false);
    }
  }, [tenantId, needsSelfLoad, fetchLifecycleData]);

  // Clear ephemeral state and single-use proofs when tenant changes.
  useEffect(() => {
    resetAllStepUp();
    setDisconnectDialogOpen(false);
    setActionError(null);
    setRotateOutcome(null);
    setTransferOutcome(null);
    setDisconnectOutcome(null);
  }, [tenantId, resetAllStepUp]);

  // Maintain valid binding selection.
  useEffect(() => {
    setSelectedBindingId((prev) => {
      if (prev && bindings.some((b) => b.binding_id === prev)) {
        return prev;
      }
      return pickDefaultBindingId(bindings);
    });
  }, [bindings]);

  const selectedBinding = useMemo(
    () => bindings.find((b) => b.binding_id === selectedBindingId) ?? null,
    [bindings, selectedBindingId],
  );

  // Clear single-use proofs whenever the selected binding changes.
  useEffect(() => {
    viewAction(undefined);
    resetAllStepUp();
    setDisconnectDialogOpen(false);
    setActionError(null);
  }, [tenantId, selectedBindingId, resetAllStepUp]);

  const usableRotateReceipts = useMemo(() => {
    if (!selectedBinding) {
      return [] as readonly CustodyReceiptStatusItem[];
    }
    return receipts.filter(
      (r) =>
        r.purpose === "ROTATE" &&
        r.receipt_usable &&
        (!r.bot_id || r.bot_id === selectedBinding.bot_id),
    );
  }, [receipts, selectedBinding]);

  useEffect(() => {
    setSelectedRotateReceiptId((prev) => {
      if (prev && usableRotateReceipts.some((r) => r.custody_receipt_id === prev)) {
        return prev;
      }
      return usableRotateReceipts[0]?.custody_receipt_id ?? "";
    });
  }, [usableRotateReceipts]);

  const eligibleTransferTargets = useMemo(
    () => availableProjects.filter((p) => p.project_id !== tenantId),
    [availableProjects, tenantId],
  );

  useEffect(() => {
    setTargetTenantId((prev) => {
      if (prev && eligibleTransferTargets.some((p) => p.project_id === prev)) {
        return prev;
      }
      return eligibleTransferTargets[0]?.project_id ?? "";
    });
  }, [eligibleTransferTargets]);

  const notifyAndRefresh = useCallback(async () => {
    await fetchLifecycleData(false);
    if (onLifecycleChanged) {
      try {
        await onLifecycleChanged();
      } catch {
        // Parent refresh failure must not discard already-confirmed server readback.
      }
    }
  }, [fetchLifecycleData, onLifecycleChanged]);

  const handleManualRefresh = useCallback(() => {
    void notifyAndRefresh();
  }, [notifyAndRefresh]);

  const handleRotateSubmit = async () => {
    if (!selectedBinding || !selectedRotateReceiptId || !rotateProof?.proofId || busyAction) {
      return;
    }
    setBusyAction("ROTATE");
    setActionError(null);
    const proofToUse = rotateProof.proofId;
    const preservedBotId = selectedBinding.bot_id;
    try {
      const env = await rotateBinding({
        tenant_id: tenantId,
        binding_id: selectedBinding.binding_id,
        custody_receipt_id: selectedRotateReceiptId,
        expected_version: selectedBinding.version,
        proof_id: proofToUse,
        idempotency_key: newIdempotencyKey("rotate"),
      });
      setRotateOutcome({
        result: env.result,
        preservedBotId,
        correlationId: env.correlation_id,
      });
      await notifyAndRefresh();
    } catch (err: unknown) {
      setActionError({
        action: "ROTATE",
        error: isApiError(err)
          ? err
          : {
              code: "UNKNOWN",
              correlation_id: null,
              retryable: false,
              httpStatus: 0,
              offline: false,
              unknown: true,
            },
      });
    } finally {
      // Single-use proof MUST be discarded after every attempt.
      setRotateProof(null);
      setRotateStepKey((k) => k + 1);
      setBusyAction(null);
    }
  };

  const handleTransferSubmit = async () => {
    if (
      !selectedBinding ||
      !targetTenantId ||
      targetTenantId === tenantId ||
      !transferProof?.proofId ||
      !transferProof.approvalId ||
      busyAction
    ) {
      return;
    }
    setBusyAction("TRANSFER");
    setActionError(null);
    const proofToUse = transferProof.proofId;
    const approvalToUse = transferProof.approvalId;
    const sourceBindingId = selectedBinding.binding_id;
    try {
      const env = await transferBinding({
        tenant_id: tenantId,
        binding_id: sourceBindingId,
        target_tenant_id: targetTenantId,
        expected_version: selectedBinding.version,
        proof_id: proofToUse,
        approval_ids: [approvalToUse],
        idempotency_key: newIdempotencyKey("transfer"),
      });
      setTransferOutcome({
        result: env.result,
        sourceBindingId,
        correlationId: env.correlation_id,
      });
      await notifyAndRefresh();
    } catch (err: unknown) {
      setActionError({
        action: "TRANSFER",
        error: isApiError(err)
          ? err
          : {
              code: "UNKNOWN",
              correlation_id: null,
              retryable: false,
              httpStatus: 0,
              offline: false,
              unknown: true,
            },
      });
    } finally {
      // Single-use proof + approval reference MUST be discarded after every attempt.
      setTransferProof(null);
      setTransferStepKey((k) => k + 1);
      setBusyAction(null);
    }
  };

  const handleCloseDisconnectDialog = useCallback(() => {
    if (busyAction === "DISCONNECT") {
      return;
    }
    setDisconnectDialogOpen(false);
    setDisconnectProof(null);
    setDisconnectStepKey((k) => k + 1);
  }, [busyAction]);

  const handleDisconnectConfirm = async () => {
    if (!selectedBinding || !disconnectProof?.proofId || busyAction) {
      return;
    }
    setBusyAction("DISCONNECT");
    setActionError(null);
    const proofToUse = disconnectProof.proofId;
    try {
      const env = await disconnectBinding({
        tenant_id: tenantId,
        binding_id: selectedBinding.binding_id,
        expected_version: selectedBinding.version,
        proof_id: proofToUse,
        idempotency_key: newIdempotencyKey("disconnect"),
      });
      setDisconnectOutcome({
        result: env.result,
        correlationId: env.correlation_id,
      });
      setDisconnectDialogOpen(false);
      await notifyAndRefresh();
    } catch (err: unknown) {
      setActionError({
        action: "DISCONNECT",
        error: isApiError(err)
          ? err
          : {
              code: "UNKNOWN",
              correlation_id: null,
              retryable: false,
              httpStatus: 0,
              offline: false,
              unknown: true,
            },
      });
    } finally {
      // Single-use proof MUST be discarded after every attempt.
      setDisconnectProof(null);
      setDisconnectStepKey((k) => k + 1);
      setBusyAction(null);
    }
  };

  // Compute effective external state so UNKNOWN is always surfaced honestly
  // and `lifecycle-external-unknown-badge` appears at most once in the DOM.
  const effectiveExternalState = useMemo(() => {
    if (selectedBinding) {
      if (disconnectOutcome && disconnectOutcome.result.binding_id === selectedBinding.binding_id) {
        return disconnectOutcome.result.external_state;
      }
      if (transferOutcome && transferOutcome.sourceBindingId === selectedBinding.binding_id) {
        return transferOutcome.result.external_state;
      }
      return selectedBinding.external_state ?? "UNKNOWN";
    }
    if (disconnectOutcome) {
      return disconnectOutcome.result.external_state;
    }
    if (transferOutcome) {
      return transferOutcome.result.external_state;
    }
    return null;
  }, [selectedBinding, disconnectOutcome, transferOutcome]);

  const isExternalUnknownOrUnverified =
    effectiveExternalState !== null && effectiveExternalState.toUpperCase() !== "CONFIRMED";

  const actionOperationLabel = (action: LifecycleActionKind): string => {
    switch (action) {
      case "ROTATE":
        return copy.opLabelRotate;
      case "TRANSFER":
        return copy.opLabelTransfer;
      case "DISCONNECT":
        return copy.opLabelDisconnect;
    }
  };

  const canRotate =
    Boolean(selectedBinding) &&
    selectedBinding?.binding_state === "ACTIVE" &&
    selectedRotateReceiptId.length > 0 &&
    Boolean(rotateProof?.proofId) &&
    busyAction === null;

  const canTransfer =
    Boolean(selectedBinding) &&
    selectedBinding?.binding_state === "ACTIVE" &&
    targetTenantId.length > 0 &&
    targetTenantId !== tenantId &&
    Boolean(transferProof?.proofId) &&
    Boolean(transferProof?.approvalId) &&
    busyAction === null;

  const canOpenDisconnect =
    Boolean(selectedBinding) &&
    selectedBinding?.binding_state !== "DISABLED" &&
    busyAction === null;

  const canConfirmDisconnect =
    Boolean(selectedBinding) && Boolean(disconnectProof?.proofId) && busyAction === null;

  const renderActionFeedback = (filterAction?: LifecycleActionKind) => {
    if (!actionError) {
      return null;
    }
    if (filterAction && actionError.action !== filterAction) {
      return null;
    }
    const { error, action } = actionError;
    if (error.unknown || error.code === "UNKNOWN") {
      return (
        <UnknownOutcomeBanner
          operationLabel={actionOperationLabel(action)}
          correlationId={error.correlation_id}
          onCheckState={handleManualRefresh}
          checkLabel={copy.refreshBtn}
          testId="lifecycle-unknown-outcome"
        />
      );
    }
    if (error.offline || error.code === "NETWORK_OFFLINE") {
      return (
        <OfflineLimitedBanner
          onRetry={handleManualRefresh}
          retryLabel={copy.refreshBtn}
          testId="lifecycle-offline-banner"
        />
      );
    }
    return (
      <ErrorState
        code={error.code}
        detail={formatFieldErrors(error, copy.fieldErrorPrefix)}
        correlationId={error.correlation_id}
        retryable={false}
        testId="lifecycle-error-banner"
      />
    );
  };

  const monoStyle = {
    fontFamily: "var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace)",
    overflowWrap: "anywhere" as const,
  };

  return (
    <section
      className="stack-md"
      data-testid="lifecycle-panel"
      aria-label={copy.title}
      style={{ minWidth: 0, boxSizing: "border-box" }}
    >
      <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "flex-start",
            justifyContent: "space-between",
            gap: "12px",
            minWidth: 0,
          }}
        >
          <div style={{ minWidth: 0, flex: "1 1 220px" }}>
            <h2 style={{ margin: 0, fontSize: "1.125rem", lineHeight: 1.3 }}>{copy.title}</h2>
            <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
              {copy.subtitle}
            </p>
          </div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="lifecycle-refresh-btn"
            disabled={refreshing || busyAction !== null}
            onClick={handleManualRefresh}
            style={{ minHeight: "44px", minWidth: "44px", flexShrink: 0 }}
          >
            {refreshing ? copy.refreshingBtn : copy.refreshBtn}
          </button>
        </div>
      </div>

      {loadError &&
        (loadError.offline || loadError.code === "NETWORK_OFFLINE" ? (
          <OfflineLimitedBanner
            onRetry={handleManualRefresh}
            retryLabel={copy.refreshBtn}
            testId="lifecycle-load-offline"
          />
        ) : loadError.unknown || loadError.code === "UNKNOWN" ? (
          <UnknownOutcomeBanner
            operationLabel={copy.title}
            correlationId={loadError.correlation_id}
            onCheckState={handleManualRefresh}
            checkLabel={copy.refreshBtn}
            testId="lifecycle-load-unknown"
          />
        ) : (
          <ErrorState
            code={loadError.code}
            correlationId={loadError.correlation_id}
            retryable={loadError.retryable}
            onRetry={handleManualRefresh}
            retryLabel={copy.refreshBtn}
            testId="lifecycle-load-error"
          />
        ))}

      {!disconnectDialogOpen && renderActionFeedback()}

      {rotateOutcome && (
        <div
          className="card stack-sm"
          data-testid="rotate-result-card"
          role="status"
          aria-live="polite"
          style={{
            minWidth: 0,
            boxSizing: "border-box",
            border: "1px solid var(--tone-ok-border, #A7F3D0)",
            backgroundColor: "var(--tone-ok-bg, #ECFDF5)",
          }}
        >
          <StatusBadge tone="ok" label={copy.rotateSuccessTitle} />
          <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
            {copy.rotateSuccessBody}
          </p>
          <details><summary>{locale === "ru" ? "Технические подробности" : "Technical details"}</summary>
          <dl
            style={{
              margin: 0,
              display: "grid",
              gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))",
              gap: "8px",
              fontSize: "0.875rem",
            }}
          >
            <div>
              <dt className="text-muted">{copy.bindingIdLabel}</dt>
              <dd style={{ margin: 0, ...monoStyle }}>{rotateOutcome.result.binding_id}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.botIdLabel}</dt>
              <dd style={{ margin: 0, ...monoStyle }}>{rotateOutcome.preservedBotId}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.credentialEpochLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>{rotateOutcome.result.credential_epoch}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.versionLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>{rotateOutcome.result.version}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.stateLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>{rotateOutcome.result.state}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.operationIdLabel}</dt>
              <dd style={{ margin: 0, ...monoStyle }}>{rotateOutcome.result.operation_id}</dd>
            </div>
            {rotateOutcome.correlationId && (
              <div>
                <dt className="text-muted">{copy.correlationIdLabel}</dt>
                <dd style={{ margin: 0, ...monoStyle }}>{rotateOutcome.correlationId}</dd>
              </div>
            )}
          </dl>
          </details>
        </div>
      )}

      {transferOutcome && (
        <div
          className="card stack-sm"
          data-testid="transfer-result-card"
          role="status"
          aria-live="polite"
          style={{
            minWidth: 0,
            boxSizing: "border-box",
            border: "1px solid var(--tone-warn-border, #FDE68A)",
            backgroundColor: "var(--tone-warn-bg, #FFFBEB)",
          }}
        >
          <div style={{ display: "flex", flexWrap: "wrap", gap: "8px", alignItems: "center" }}>
            <StatusBadge tone="ok" label={copy.transferSuccessTitle} />
            {!selectedBinding && isExternalUnknownOrUnverified && (
              <StatusBadge
                tone="warn"
                icon="?"
                label={externalStateLabel(transferOutcome.result.external_state, copy)}
                testId="lifecycle-external-unknown-badge"
                role="status"
              />
            )}
          </div>
          <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
            {copy.transferSuccessBody}
          </p>
          <details><summary>{locale === "ru" ? "Технические подробности" : "Technical details"}</summary>
          <dl
            style={{
              margin: 0,
              display: "grid",
              gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))",
              gap: "8px",
              fontSize: "0.875rem",
            }}
          >
            <div>
              <dt className="text-muted">{copy.sourceStateLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>{transferOutcome.result.local_state}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.sourceVersionLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>{transferOutcome.result.source_version}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.targetProjectLabel}</dt>
              <dd style={{ margin: 0, ...monoStyle }}>{transferOutcome.result.target_tenant_id}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.targetBindingIdLabel}</dt>
              <dd style={{ margin: 0, ...monoStyle }}>
                {transferOutcome.result.target_binding_id}
              </dd>
            </div>
            <div>
              <dt className="text-muted">{copy.targetStateLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>{transferOutcome.result.state}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.externalStateLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>
                {transferOutcome.result.external_state}
              </dd>
            </div>
            <div>
              <dt className="text-muted">{copy.operationIdLabel}</dt>
              <dd style={{ margin: 0, ...monoStyle }}>{transferOutcome.result.operation_id}</dd>
            </div>
            {transferOutcome.correlationId && (
              <div>
                <dt className="text-muted">{copy.correlationIdLabel}</dt>
                <dd style={{ margin: 0, ...monoStyle }}>{transferOutcome.correlationId}</dd>
              </div>
            )}
          </dl>
          </details>
        </div>
      )}

      {disconnectOutcome && (
        <div
          className="card stack-sm"
          data-testid="disconnect-result-card"
          role="status"
          aria-live="polite"
          style={{
            minWidth: 0,
            boxSizing: "border-box",
            border: "1px solid var(--tone-warn-border, #FDE68A)",
            backgroundColor: "var(--tone-warn-bg, #FFFBEB)",
          }}
        >
          <div style={{ display: "flex", flexWrap: "wrap", gap: "8px", alignItems: "center" }}>
            <StatusBadge tone="warn" label={copy.disconnectSuccessTitle} />
            {!selectedBinding && !transferOutcome && isExternalUnknownOrUnverified && (
              <StatusBadge
                tone="warn"
                icon="?"
                label={externalStateLabel(disconnectOutcome.result.external_state, copy)}
                testId="lifecycle-external-unknown-badge"
                role="status"
              />
            )}
          </div>
          <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
            {copy.disconnectSuccessBody}
          </p>
          <details><summary>{locale === "ru" ? "Технические подробности" : "Technical details"}</summary>
          <dl
            style={{
              margin: 0,
              display: "grid",
              gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))",
              gap: "8px",
              fontSize: "0.875rem",
            }}
          >
            <div>
              <dt className="text-muted">{copy.bindingIdLabel}</dt>
              <dd style={{ margin: 0, ...monoStyle }}>{disconnectOutcome.result.binding_id}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.stateLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>{disconnectOutcome.result.state}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.versionLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>{disconnectOutcome.result.version}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.externalStateLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 700 }}>
                {disconnectOutcome.result.external_state}
              </dd>
            </div>
            <div>
              <dt className="text-muted">{copy.operationIdLabel}</dt>
              <dd style={{ margin: 0, ...monoStyle }}>{disconnectOutcome.result.operation_id}</dd>
            </div>
            {disconnectOutcome.correlationId && (
              <div>
                <dt className="text-muted">{copy.correlationIdLabel}</dt>
                <dd style={{ margin: 0, ...monoStyle }}>{disconnectOutcome.correlationId}</dd>
              </div>
            )}
          </dl>
          </details>
        </div>
      )}

      {loading ? (
        <LoadingState message={copy.loadingLabel} testId="lifecycle-loading" />
      ) : bindings.length === 0 || !selectedBinding ? (
        <EmptyState
          title={copy.emptyTitle}
          message={copy.emptyMessage}
          actionLabel={copy.refreshBtn}
          onAction={handleManualRefresh}
          actionTestId="lifecycle-empty-refresh-btn"
          testId="lifecycle-empty"
        />
      ) : (
        <>
          {/* Binding selector & readback summary */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <h3 style={{ margin: 0, fontSize: "1rem" }}>{copy.summaryTitle}</h3>
            <div className="stack-xs" style={{ minWidth: 0 }}>
              <label
                htmlFor={bindingSelectId}
                style={{ display: "block", fontWeight: 600, fontSize: "0.875rem" }}
              >
                {copy.bindingSelectLabel}
              </label>
              <select
                id={bindingSelectId}
                data-testid="lifecycle-binding-select"
                value={selectedBinding.binding_id}
                disabled={busyAction !== null}
                onChange={(ev) => setSelectedBindingId(ev.target.value)}
                style={{
                  width: "100%",
                  minHeight: "44px",
                  padding: "8px 12px",
                  borderRadius: "8px",
                  border: "1px solid var(--border-strong, #CBD5E1)",
                  backgroundColor: "var(--bg-surface, #FFFFFF)",
                  color: "var(--ink-primary, #0F172A)",
                  boxSizing: "border-box",
                }}
              >
                {bindings.map((b) => (
                  <option key={b.binding_id} value={b.binding_id}>
                    {locale === "ru" ? "Бот" : "Bot"} {b.bot_id} · {bindingStateMeta(b.binding_state, copy).label}
                    {bindings.filter(other => other.bot_id === b.bot_id).length > 1 ? " · " + b.binding_id : ""}
                  </option>
                ))}
              </select>
            </div>

            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                gap: "8px",
                paddingTop: "4px",
              }}
            >
              <StatusBadge
                tone={bindingStateMeta(selectedBinding.binding_state, copy).tone}
                label={bindingStateMeta(selectedBinding.binding_state, copy).label}
                testId="lifecycle-binding-state-badge"
              />
              {isExternalUnknownOrUnverified && effectiveExternalState ? (
                <StatusBadge
                  tone="warn"
                  icon="?"
                  label={externalStateLabel(effectiveExternalState, copy)}
                  testId="lifecycle-external-unknown-badge"
                  role="status"
                />
              ) : (
                <StatusBadge
                  tone="ok"
                  label={copy.externalConfirmed}
                  testId="lifecycle-external-confirmed-badge"
                  role="status"
                />
              )}
            </div>

            {isExternalUnknownOrUnverified && (
              <p className="text-muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
                {copy.externalUnknownHint}
              </p>
            )}

            <details>
              <summary>{locale === "ru" ? "Технические подробности" : "Technical details"}</summary>
              <p>CR-01.binding.rotate.v1 · CR-01.binding.transfer.v1 · CR-01.binding.disconnect.v1</p>
              {usableRotateReceipts.map((r,i) => <p key={r.custody_receipt_id}>{i+1} · {r.custody_receipt_id} · v{r.credential_version}</p>)}
            <dl
              style={{
                margin: 0,
                display: "grid",
                gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))",
                gap: "8px",
                fontSize: "0.875rem",
              }}
            >
              <div>
                <dt className="text-muted">{copy.bindingIdLabel}</dt>
                <dd style={{ margin: 0, ...monoStyle }}>{selectedBinding.binding_id}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.botIdLabel}</dt>
                <dd style={{ margin: 0, ...monoStyle }}>{selectedBinding.bot_id}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.resourceIdLabel}</dt>
                <dd style={{ margin: 0, ...monoStyle }}>{selectedBinding.primary_resource_id}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.bindingEpochLabel}</dt>
                <dd style={{ margin: 0, fontWeight: 600 }}>{selectedBinding.binding_epoch}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.credentialEpochLabel}</dt>
                <dd style={{ margin: 0, fontWeight: 600 }}>{selectedBinding.credential_epoch}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.versionLabel}</dt>
                <dd style={{ margin: 0, fontWeight: 600 }}>{selectedBinding.version}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.checkedAtLabel}</dt>
                <dd style={{ margin: 0 }}>{formatUtcDateTime(selectedBinding.checked_at)}</dd>
              </div>
            </dl>
            </details>
          </div>

          {!actionView ? <div className="r4-section">
            <button className="r4-secondary" onClick={() => viewAction("ROTATE")}>{copy.rotateTitle}</button>
            <button className="r4-secondary" onClick={() => viewAction("TRANSFER")}>{copy.transferTitle}</button>
            <button className="r4-danger" onClick={() => viewAction("DISCONNECT")}>{copy.disconnectTitle}</button>
          </div> : <section data-r4-level="binding-action" className="r4-section">
            <button data-r4-back className="r4-back" disabled={busyAction !== null || disconnectDialogOpen}
              onClick={() => { resetAllStepUp(); viewAction(undefined); }}>
              ← {copy.title}
            </button>
            {actionView === "ROTATE" && <>
          {/* 1. Credential Rotation (FC-BYOB-ROTATE) */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div>
              <h3 style={{ margin: 0, fontSize: "1rem" }}>{copy.rotateTitle}</h3>
              <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
                {copy.rotateDescription}
              </p>
            </div>

            {selectedBinding.binding_state !== "ACTIVE" && (
              <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem", fontWeight: 600 }}>
                {copy.rotateRequiresActiveHint}
              </p>
            )}

            <div className="stack-xs" style={{ minWidth: 0 }}>
              <label
                htmlFor={rotateSelectId}
                style={{ display: "block", fontWeight: 600, fontSize: "0.875rem" }}
              >
                {copy.rotateReceiptLabel}
              </label>
              <select
                id={rotateSelectId}
                data-testid="rotate-receipt-select"
                value={selectedRotateReceiptId}
                disabled={
                  selectedBinding.binding_state !== "ACTIVE" ||
                  usableRotateReceipts.length === 0 ||
                  busyAction !== null
                }
                onChange={(ev) => setSelectedRotateReceiptId(ev.target.value)}
                style={{
                  width: "100%",
                  minHeight: "44px",
                  padding: "8px 12px",
                  borderRadius: "8px",
                  border: "1px solid var(--border-strong, #CBD5E1)",
                  backgroundColor: "var(--bg-surface, #FFFFFF)",
                  color: "var(--ink-primary, #0F172A)",
                  boxSizing: "border-box",
                }}
              >
                {usableRotateReceipts.length === 0 ? (
                  <option value="">{copy.rotateReceiptEmptyOption}</option>
                ) : (
                  usableRotateReceipts.map((r,index) => (
                    <option key={r.custody_receipt_id} value={r.custody_receipt_id}>
                      {index + 1} · {r.bot_id}
                    </option>
                  ))
                )}
              </select>
              {usableRotateReceipts.length === 0 && (
                <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.8125rem" }}>
                  {copy.rotateReceiptHint}
                </p>
              )}
            </div>

            <StepUpPanel
              key={`rotate-${selectedBinding.binding_id}-${rotateStepKey}`}
              scope={scope}
              intentCommandId="CR-01.binding.rotate.v1"
              intentTargetId={selectedBinding.binding_id}
              disabled={selectedBinding.binding_state !== "ACTIVE" || busyAction !== null}
              testIdPrefix="rotate-stepup"
              onReady={(payload) => setRotateProof(payload)}
            />

            <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: "8px" }}>
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="rotate-submit-btn"
                disabled={!canRotate}
                onClick={handleRotateSubmit}
                style={{ minHeight: "44px", minWidth: "44px" }}
              >
                {busyAction === "ROTATE" ? copy.rotateBusyBtn : copy.rotateSubmitBtn}
              </button>
              {rotateProof && <StatusBadge tone="ok" label={copy.proofReadyBadge} />}
            </div>
          </div>

            </>}
            {actionView === "TRANSFER" && <>
          {/* 2. Binding Transfer with Dual Approval (FC-BYOB-TRANSFER) */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div>
              <h3 style={{ margin: 0, fontSize: "1rem" }}>{copy.transferTitle}</h3>
              <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
                {copy.transferDescription}
              </p>
            </div>

            {selectedBinding.binding_state !== "ACTIVE" && (
              <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem", fontWeight: 600 }}>
                {copy.transferRequiresActiveHint}
              </p>
            )}

            <div className="stack-xs" style={{ minWidth: 0 }}>
              <label
                htmlFor={transferSelectId}
                style={{ display: "block", fontWeight: 600, fontSize: "0.875rem" }}
              >
                {copy.transferTargetLabel}
              </label>
              <select
                id={transferSelectId}
                data-testid="transfer-target-select"
                value={targetTenantId}
                disabled={
                  selectedBinding.binding_state !== "ACTIVE" ||
                  eligibleTransferTargets.length === 0 ||
                  busyAction !== null
                }
                onChange={(ev) => setTargetTenantId(ev.target.value)}
                style={{
                  width: "100%",
                  minHeight: "44px",
                  padding: "8px 12px",
                  borderRadius: "8px",
                  border: "1px solid var(--border-strong, #CBD5E1)",
                  backgroundColor: "var(--bg-surface, #FFFFFF)",
                  color: "var(--ink-primary, #0F172A)",
                  boxSizing: "border-box",
                }}
              >
                {eligibleTransferTargets.length === 0 ? (
                  <option value="">{copy.transferTargetEmptyOption}</option>
                ) : (
                  eligibleTransferTargets.map((proj) => (
                    <option key={proj.project_id} value={proj.project_id}>
                      {proj.name} ({proj.project_id})
                    </option>
                  ))
                )}
              </select>
              {eligibleTransferTargets.length === 0 && (
                <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.8125rem" }}>
                  {copy.transferNoTargetHint}
                </p>
              )}
            </div>

            <StepUpPanel
              key={`transfer-${selectedBinding.binding_id}-${transferStepKey}`}
              scope={scope}
              intentCommandId="CR-01.binding.transfer.v1"
              intentTargetId={selectedBinding.binding_id}
              requireApproval={true}
              disabled={
                selectedBinding.binding_state !== "ACTIVE" ||
                eligibleTransferTargets.length === 0 ||
                busyAction !== null
              }
              testIdPrefix="transfer-stepup"
              onReady={(payload) => setTransferProof(payload)}
            />

            {!transferProof?.approvalId && (
              <p className="text-muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
                {copy.transferApprovalRequiredHint}
              </p>
            )}

            <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: "8px" }}>
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="transfer-submit-btn"
                disabled={!canTransfer}
                onClick={handleTransferSubmit}
                style={{ minHeight: "44px", minWidth: "44px" }}
              >
                {busyAction === "TRANSFER" ? copy.transferBusyBtn : copy.transferSubmitBtn}
              </button>
              {transferProof?.proofId && transferProof.approvalId && (
                <StatusBadge tone="ok" label={copy.approvalReadyBadge} />
              )}
            </div>
          </div>

            </>}
            {actionView === "DISCONNECT" && <>
          {/* 3. Binding Disconnect via SafeDialog (FC-BYOB-DISCONNECT) */}
          <div
            className="card stack-sm"
            style={{
              minWidth: 0,
              boxSizing: "border-box",
              border: "1px solid var(--tone-danger-border, #FECACA)",
            }}
          >
            <div>
              <h3
                style={{
                  margin: 0,
                  fontSize: "1rem",
                  color: "var(--tone-danger-ink, #B91C1C)",
                }}
              >
                {copy.disconnectTitle}
              </h3>
              <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
                {copy.disconnectDescription}
              </p>
            </div>

            {selectedBinding.binding_state === "DISABLED" && (
              <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem", fontWeight: 600 }}>
                {copy.disconnectAlreadyDisabledHint}
              </p>
            )}

            <div>
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="disconnect-open-btn"
                disabled={!canOpenDisconnect}
                onClick={() => {
                  setActionError(null);
                  setDisconnectProof(null);
                  setDisconnectStepKey((k) => k + 1);
                  setDisconnectDialogOpen(true);
                }}
                style={{
                  minHeight: "44px",
                  minWidth: "44px",
                  borderColor: "var(--tone-danger-ink, #B91C1C)",
                  color: "var(--tone-danger-ink, #B91C1C)",
                }}
              >
                {copy.disconnectOpenBtn}
              </button>
            </div>
          </div>

            </>}
          </section>}
          <SafeDialog
            open={disconnectDialogOpen}
            title={copy.disconnectDialogTitle}
            description={copy.disconnectDialogDescription}
            onClose={handleCloseDisconnectDialog}
            closeOnBackdrop={busyAction !== "DISCONNECT"}
            testId="disconnect-dialog"
            footer={
              <>
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="disconnect-cancel-btn"
                  disabled={busyAction === "DISCONNECT"}
                  onClick={handleCloseDisconnectDialog}
                  style={{ minHeight: "44px", minWidth: "44px" }}
                >
                  {copy.disconnectCancelBtn}
                </button>
                <button
                  type="button"
                  className="btn btn-primary touch-target"
                  data-testid="disconnect-confirm-btn"
                  disabled={!canConfirmDisconnect}
                  onClick={handleDisconnectConfirm}
                  style={{
                    minHeight: "44px",
                    minWidth: "44px",
                    backgroundColor: "var(--tone-danger-ink, #B91C1C)",
                    borderColor: "var(--tone-danger-ink, #B91C1C)",
                    color: "#FFFFFF",
                  }}
                >
                  {busyAction === "DISCONNECT"
                    ? copy.disconnectBusyBtn
                    : copy.disconnectConfirmBtn}
                </button>
              </>
            }
          >
            <div
              className="stack-xs"
              style={{
                padding: "12px",
                borderRadius: "10px",
                border: "1px solid var(--tone-warn-border, #FDE68A)",
                backgroundColor: "var(--tone-warn-bg, #FFFBEB)",
                fontSize: "0.875rem",
              }}
            >
              <p style={{ margin: 0, fontWeight: 600 }}>{copy.disconnectWarningLocal}</p>
              <p style={{ margin: "6px 0 0", color: "var(--tone-warn-ink, #B45309)" }}>
                {copy.disconnectWarningExternal}
              </p>
            </div>

            <dl
              style={{
                margin: 0,
                display: "grid",
                gridTemplateColumns: "repeat(auto-fit, minmax(140px, 1fr))",
                gap: "8px",
                fontSize: "0.8125rem",
              }}
            >
              <div>
                <dt className="text-muted">{copy.bindingIdLabel}</dt>
                <dd style={{ margin: 0, ...monoStyle }}>{selectedBinding.binding_id}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.botIdLabel}</dt>
                <dd style={{ margin: 0, ...monoStyle }}>{selectedBinding.bot_id}</dd>
              </div>
            </dl>
            <details><summary>{locale === "ru" ? "Технические подробности" : "Technical details"}</summary>{copy.versionLabel} · {selectedBinding.version}</details>

            {renderActionFeedback("DISCONNECT")}

            <StepUpPanel
              key={`disconnect-${selectedBinding.binding_id}-${disconnectStepKey}`}
              scope={scope}
              intentCommandId="CR-01.binding.disconnect.v1"
              intentTargetId={selectedBinding.binding_id}
              disabled={busyAction !== null}
              testIdPrefix="disconnect-stepup"
              onReady={(payload) => setDisconnectProof(payload)}
            />
          </SafeDialog>
        </>
      )}
    </section>
  );
}

export default BindingLifecyclePanel;
