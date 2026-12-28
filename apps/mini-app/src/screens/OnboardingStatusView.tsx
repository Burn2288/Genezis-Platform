import "../components/S4R6.css";
import {
  cloneElement,
  isValidElement,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactElement,
  type ReactNode,
} from "react";
import { isApiError } from "../api/client";
import { readCommunityHome, readOnboardingProjection } from "../api/onboarding";
import type {
  ApiError,
  HomeReadResult,
  OnboardingSelfProjection,
  ScopeSelector,
} from "../api/types";
import {
  AttributionCaptureSummary,
  type AttributionCaptureSummaryProps,
  type TouchHistoryItem,
} from "../components/AttributionCaptureSummary";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";
import { SourceCorrectionPanel } from "./SourceCorrectionPanel";

export interface OnboardingStatusViewProps {
  readonly communityId: string;
  readonly tenantId?: string;
  readonly submissionId?: string | null;
  readonly attributionSlot?: ReactNode;
  readonly onStartOrResume?: () => void;
  readonly onBackToHome?: () => void;
  readonly onProjectionLoaded?: (projection: OnboardingSelfProjection | null) => void;
}

interface Dev28SelfProjectionFields {
  readonly touchHistory: readonly TouchHistoryItem[] | null;
  readonly firstTouch: TouchHistoryItem | null;
  readonly lastTouch: TouchHistoryItem | null;
  readonly confirmedEntryGeneration: number | null;
  readonly reusedFromSubmissionId: string | null;
  readonly correctionId: string | null;
  readonly correctionState: string | null;
  readonly deletionState: string | null;
}

function extractDev28Fields(
  projection: OnboardingSelfProjection | null,
): Dev28SelfProjectionFields {
  if (!projection) {
    return {
      touchHistory: null,
      firstTouch: null,
      lastTouch: null,
      confirmedEntryGeneration: null,
      reusedFromSubmissionId: null,
      correctionId: null,
      correctionState: null,
      deletionState: null,
    };
  }
  const raw = projection as unknown as Record<string, unknown>;
  const touchHistory = Array.isArray(raw.touch_history)
    ? (raw.touch_history as readonly TouchHistoryItem[])
    : null;
  const firstTouch =
    raw.first_touch && typeof raw.first_touch === "object"
      ? (raw.first_touch as TouchHistoryItem)
      : null;
  const lastTouch =
    raw.last_touch && typeof raw.last_touch === "object"
      ? (raw.last_touch as TouchHistoryItem)
      : null;
  const confirmedEntryGeneration =
    typeof raw.confirmed_entry_generation === "number"
      ? raw.confirmed_entry_generation
      : null;
  const reusedFromSubmissionId =
    typeof raw.reused_from_submission_id === "string"
      ? raw.reused_from_submission_id
      : null;
  const correctionId =
    typeof raw.correction_id === "string" ? raw.correction_id : null;
  const correctionState =
    typeof raw.correction_state === "string" ? raw.correction_state : null;
  const deletionState =
    typeof raw.deletion_state === "string" ? raw.deletion_state : null;

  return {
    touchHistory,
    firstTouch,
    lastTouch,
    confirmedEntryGeneration,
    reusedFromSubmissionId,
    correctionId,
    correctionState,
    deletionState,
  };
}

interface Dev30DecisionFields {
  readonly decisionState: string | null;
  readonly decisionRequestId: string | null;
  readonly decisionVersion: number | null;
  readonly decisionReason: string | null;
  readonly decisionOverridden: boolean;
  readonly decisionNextStep: string | null;
  readonly decisionOperationId: string | null;
  readonly decisionOperationState: string | null;
  readonly decisionTelegramObservation: string | null;
  readonly decisionUpdatedAt: string | null;
}

const ACTIVE_DECISION_STATES = new Set([
  "PENDING",
  "APPROVED",
  "DECLINED",
  "CANCELLED",
  "EXPIRED",
]);

function extractDev30DecisionFields(
  projection: OnboardingSelfProjection | null,
  rawResult: Record<string, unknown> | null,
): Dev30DecisionFields {
  const selfRaw = projection ? (projection as unknown as Record<string, unknown>) : null;
  const readStr = (key: string): string | null => {
    const fromSelf = selfRaw?.[key];
    if (typeof fromSelf === "string" && fromSelf.trim().length > 0) {
      return fromSelf;
    }
    const fromTop = rawResult?.[key];
    if (typeof fromTop === "string" && fromTop.trim().length > 0) {
      return fromTop;
    }
    return null;
  };
  const readNum = (key: string): number | null => {
    const fromSelf = selfRaw?.[key];
    if (typeof fromSelf === "number" && Number.isFinite(fromSelf)) {
      return fromSelf;
    }
    const fromTop = rawResult?.[key];
    if (typeof fromTop === "number" && Number.isFinite(fromTop)) {
      return fromTop;
    }
    return null;
  };
  const readBool = (key: string): boolean =>
    selfRaw?.[key] === true || rawResult?.[key] === true;

  const rawState = readStr("decision_state");
  const normalizedState = rawState ? rawState.toUpperCase() : null;
  const decisionState =
    normalizedState && ACTIVE_DECISION_STATES.has(normalizedState) ? normalizedState : null;

  return {
    decisionState,
    decisionRequestId: readStr("decision_request_id"),
    decisionVersion: readNum("decision_version"),
    decisionReason: readStr("decision_reason"),
    decisionOverridden: readBool("decision_overridden"),
    decisionNextStep: readStr("decision_next_step"),
    decisionOperationId: readStr("decision_operation_id"),
    decisionOperationState: readStr("decision_operation_state"),
    decisionTelegramObservation: readStr("decision_telegram_observation"),
    decisionUpdatedAt: readStr("decision_updated_at"),
  };
}

interface Dev31GrantItem {
  readonly grant_id: string;
  readonly version: number;
  readonly resource_id: string;
  readonly resource_name: string;
  readonly kind: string;
  readonly state: string;
  readonly reason: string | null;
  readonly source_policy_id: string | null;
  readonly source_policy_revision: number | null;
  readonly last_operation_id: string | null;
  readonly observation_state: string;
  readonly updated_at: string | null;
}

interface Dev31StarterPolicyPin {
  readonly policy_id: string;
  readonly policy_revision: number;
  readonly granted_resource_ids: readonly string[];
  readonly pinned_at: string | null;
}

interface Dev31InitialSpacesSummary {
  readonly policy_id: string | null;
  readonly policy_revision: number | null;
  readonly starter_count: number;
  readonly active_grants_count: number;
  readonly revoked_grants_count: number;
  readonly expired_grants_count: number;
}

interface Dev31GrantFields {
  readonly accessGrants: readonly Dev31GrantItem[];
  readonly starterPolicyPin: Dev31StarterPolicyPin | null;
  readonly initialSpacesSummary: Dev31InitialSpacesSummary | null;
}

function parseDev31GrantItem(raw: unknown): Dev31GrantItem | null {
  if (!raw || typeof raw !== "object") {
    return null;
  }
  const obj = raw as Record<string, unknown>;
  const grantId = typeof obj.grant_id === "string" ? obj.grant_id : null;
  const resourceId = typeof obj.resource_id === "string" ? obj.resource_id : null;
  const state = typeof obj.state === "string" ? obj.state : null;
  if (!grantId || !resourceId || !state) {
    return null;
  }
  return {
    grant_id: grantId,
    version: typeof obj.version === "number" && Number.isFinite(obj.version) ? obj.version : 1,
    resource_id: resourceId,
    resource_name:
      typeof obj.resource_name === "string" && obj.resource_name.trim().length > 0
        ? obj.resource_name
        : resourceId,
    kind: typeof obj.kind === "string" ? obj.kind : "PRIVATE_CHAT",
    state,
    reason:
      typeof obj.reason === "string" && obj.reason.trim().length > 0 ? obj.reason : null,
    source_policy_id:
      typeof obj.source_policy_id === "string" && obj.source_policy_id.trim().length > 0
        ? obj.source_policy_id
        : null,
    source_policy_revision:
      typeof obj.source_policy_revision === "number" && Number.isFinite(obj.source_policy_revision)
        ? obj.source_policy_revision
        : null,
    last_operation_id:
      typeof obj.last_operation_id === "string" && obj.last_operation_id.trim().length > 0
        ? obj.last_operation_id
        : null,
    observation_state:
      typeof obj.observation_state === "string" && obj.observation_state.trim().length > 0
        ? obj.observation_state
        : "UNKNOWN",
    updated_at:
      typeof obj.updated_at === "string" && obj.updated_at.trim().length > 0
        ? obj.updated_at
        : null,
  };
}

function extractDev31GrantFields(
  projection: OnboardingSelfProjection | null,
  rawResult: Record<string, unknown> | null,
): Dev31GrantFields {
  const selfRaw = projection ? (projection as unknown as Record<string, unknown>) : null;
  const rawGrants = Array.isArray(selfRaw?.access_grants)
    ? selfRaw.access_grants
    : Array.isArray(rawResult?.access_grants)
      ? rawResult.access_grants
      : [];

  const accessGrants: Dev31GrantItem[] = [];
  for (const item of rawGrants) {
    const parsed = parseDev31GrantItem(item);
    if (parsed) {
      accessGrants.push(parsed);
    }
  }

  const rawPin =
    selfRaw?.starter_policy_pin && typeof selfRaw.starter_policy_pin === "object"
      ? (selfRaw.starter_policy_pin as Record<string, unknown>)
      : rawResult?.starter_policy_pin && typeof rawResult.starter_policy_pin === "object"
        ? (rawResult.starter_policy_pin as Record<string, unknown>)
        : null;

  let starterPolicyPin: Dev31StarterPolicyPin | null = null;
  if (
    rawPin &&
    typeof rawPin.policy_id === "string" &&
    typeof rawPin.policy_revision === "number" &&
    Number.isFinite(rawPin.policy_revision)
  ) {
    const grantedIds = Array.isArray(rawPin.granted_resource_ids)
      ? rawPin.granted_resource_ids.filter((id): id is string => typeof id === "string")
      : [];
    starterPolicyPin = {
      policy_id: rawPin.policy_id,
      policy_revision: rawPin.policy_revision,
      granted_resource_ids: grantedIds,
      pinned_at:
        typeof rawPin.pinned_at === "string" && rawPin.pinned_at.trim().length > 0
          ? rawPin.pinned_at
          : null,
    };
  }

  const rawSummary =
    selfRaw?.initial_spaces_summary && typeof selfRaw.initial_spaces_summary === "object"
      ? (selfRaw.initial_spaces_summary as Record<string, unknown>)
      : rawResult?.initial_spaces_summary && typeof rawResult.initial_spaces_summary === "object"
        ? (rawResult.initial_spaces_summary as Record<string, unknown>)
        : null;

  let initialSpacesSummary: Dev31InitialSpacesSummary | null = null;
  if (rawSummary) {
    initialSpacesSummary = {
      policy_id: typeof rawSummary.policy_id === "string" ? rawSummary.policy_id : null,
      policy_revision:
        typeof rawSummary.policy_revision === "number" && Number.isFinite(rawSummary.policy_revision)
          ? rawSummary.policy_revision
          : null,
      starter_count:
        typeof rawSummary.starter_count === "number" && Number.isFinite(rawSummary.starter_count)
          ? rawSummary.starter_count
          : 0,
      active_grants_count:
        typeof rawSummary.active_grants_count === "number" &&
        Number.isFinite(rawSummary.active_grants_count)
          ? rawSummary.active_grants_count
          : 0,
      revoked_grants_count:
        typeof rawSummary.revoked_grants_count === "number" &&
        Number.isFinite(rawSummary.revoked_grants_count)
          ? rawSummary.revoked_grants_count
          : 0,
      expired_grants_count:
        typeof rawSummary.expired_grants_count === "number" &&
        Number.isFinite(rawSummary.expired_grants_count)
          ? rawSummary.expired_grants_count
          : 0,
    };
  }

  return {
    accessGrants,
    starterPolicyPin,
    initialSpacesSummary,
  };
}

interface StatusCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly recheckBtn: string;
  readonly recheckingBtn: string;
  readonly recheckHint: string;
  readonly loadingLabel: string;
  readonly backToHomeBtn: string;
  readonly actionStartBtn: string;
  readonly actionResumeBtn: string;
  readonly actionRestartBtn: string;
  readonly communityLabel: string;
  readonly rowSubmissionTitle: string;
  readonly rowDecisionTitle: string;
  readonly rowGrantTitle: string;
  readonly rowObservationTitle: string;
  readonly rowOperationTitle: string;
  readonly subNotStartedBadge: string;
  readonly subInProgressBadge: string;
  readonly subSubmittedBadge: string;
  readonly subExpiredBadge: string;
  readonly subDeletionPendingBadge: string;
  readonly subDeletedBadge: string;
  readonly subNotStartedDesc: string;
  readonly subInProgressDesc: string;
  readonly subSubmittedDesc: string;
  readonly subExpiredDesc: string;
  readonly subDeletionPendingDesc: string;
  readonly subDeletedDesc: string;
  readonly decisionNotIssuedBadge: string;
  readonly decisionNotIssuedDesc: string;
  readonly decisionPendingBadge: string;
  readonly decisionPendingDesc: string;
  readonly decisionApprovedBadge: string;
  readonly decisionApprovedOverriddenBadge: string;
  readonly decisionApprovedDesc: string;
  readonly decisionDeclinedBadge: string;
  readonly decisionDeclinedOverriddenBadge: string;
  readonly decisionDeclinedDesc: string;
  readonly decisionCancelledBadge: string;
  readonly decisionCancelledDesc: string;
  readonly decisionExpiredBadge: string;
  readonly decisionExpiredDesc: string;
  readonly decisionReasonLabel: string;
  readonly decisionNextStepLabel: string;
  readonly decisionOperationLabel: string;
  readonly decisionUpdatedAtLabel: string;
  readonly nextStepAwaitingReviewer: string;
  readonly nextStepApprovedStrict: string;
  readonly nextStepApprovedFlexible: string;
  readonly nextStepApprovedGeneric: string;
  readonly nextStepTelegramObserved: string;
  readonly nextStepDeclined: string;
  readonly nextStepCancelled: string;
  readonly nextStepExpired: string;
  readonly grantNoneBadge: string;
  readonly grantNoneDesc: string;
  readonly grantGrantedBadge: string;
  readonly grantGrantedDesc: string;
  readonly grantRevokedBadge: string;
  readonly grantRevokedDesc: string;
  readonly grantExpiredBadge: string;
  readonly grantExpiredDesc: string;
  readonly grantItemGranted: string;
  readonly grantItemRevoked: string;
  readonly grantItemExpired: string;
  readonly grantStarterPinTitle: string;
  readonly grantStarterPinNote: string;
  readonly grantStarterRevisionLabel: string;
  readonly grantStarterCountLabel: string;
  readonly grantPinnedAtLabel: string;
  readonly grantObsPrefix: string;
  readonly grantPolicyRevPrefix: string;
  readonly obsUnknownBadge: string;
  readonly obsUnknownDesc: string;
  readonly obsPresentBadge: string;
  readonly obsPresentDesc: string;
  readonly obsAbsentBadge: string;
  readonly obsAbsentDesc: string;
  readonly opNoneBadge: string;
  readonly opNoneDesc: string;
  readonly opLinkedDesc: string;
  readonly submissionIdLabel: string;
  readonly versionLabel: string;
  readonly frozenFormVersionLabel: string;
  readonly frozenRulesVersionLabel: string;
  readonly rulesAcceptedLabel: string;
  readonly submittedAtLabel: string;
  readonly expiresAtLabel: string;
  readonly expiryReasonLabel: string;
  readonly observedAtLabel: string;
  readonly notObservedValue: string;
  readonly yesValue: string;
  readonly noValue: string;
  readonly expiryReasonPolicyReplaced: string;
  readonly expiryReasonTtlExpired: string;
  readonly lastCheckedLabel: string;
}

const COPY: Record<"ru" | "en", StatusCopy> = {
  ru: {
    title: "Статус анкеты и доступа",
    subtitle:
      "Раздельные серверные статусы заявки, решения о допуске, доступа, наблюдения Telegram и внешних операций.",
    recheckBtn: "Проверить статус повторно",
    recheckingBtn: "Проверка статуса…",
    recheckHint:
      "Повторная проверка только читает актуальное состояние сервера и никогда не создаёт дубликат отправки.",
    loadingLabel: "Загрузка актуального статуса…",
    backToHomeBtn: "На главную сообщества",
    actionStartBtn: "Начать анкету",
    actionResumeBtn: "Продолжить заполнение",
    actionRestartBtn: "Начать новую попытку",
    communityLabel: "Сообщество",
    rowSubmissionTitle: "1. Статус анкеты",
    rowDecisionTitle: "2. Запрос и решение о допуске",
    rowGrantTitle: "3. Доступ к сообществу",
    rowObservationTitle: "4. Наблюдение членства Telegram",
    rowOperationTitle: "5. Внешние операции",
    subNotStartedBadge: "Не начата (NOT_STARTED)",
    subInProgressBadge: "Черновик в работе (IN_PROGRESS)",
    subSubmittedBadge: "Отправлена (SUBMITTED)",
    subExpiredBadge: "Срок истёк (EXPIRED)",
    subDeletionPendingBadge: "Ожидает удаления (DELETION_PENDING)",
    subDeletedBadge: "Удалена (DELETED)",
    subNotStartedDesc: "Попытка прохождения анкеты в этом сообществе ещё не создавалась.",
    subInProgressDesc:
      "Черновик сохранён на сервере и привязан к зафиксированным версиям анкеты и правил.",
    subSubmittedDesc:
      "Анкета зафиксирована на сервере в статусе SUBMITTED. Отправка анкеты сама по себе НЕ означает одобрение или выдачу доступа.",
    subExpiredDesc:
      "Предыдущая попытка истекла и больше не редактируется. Вы можете начать новую попытку по актуальным правилам.",
    subDeletionPendingDesc:
      "Ответ скрыт из активного чтения и аналитики и ожидает подтверждения барьера восстановления. Учётная запись и права доступа не затронуты.",
    subDeletedDesc:
      "Ответ удалён и подтверждён по всем контурам приватности. Операционная учётная запись и независимые права доступа сохранены.",
    decisionNotIssuedBadge: "Решение не вынесено",
    decisionNotIssuedDesc:
      "Решение о допуске ещё не принималось. После отправки анкеты заявка автоматически поступит в очередь рассмотрения.",
    decisionPendingBadge: "Заявка ожидает рассмотрения",
    decisionPendingDesc:
      "Заявка находится в очереди рассмотрения. Отправка анкеты не выдаёт доступ автоматически.",
    decisionApprovedBadge: "Заявка одобрена",
    decisionApprovedOverriddenBadge: "Заявка одобрена (пересмотрено владельцем)",
    decisionApprovedDesc:
      "Сервер зафиксировал одобрение заявки. Фактическое членство в чате Telegram отслеживается независимо в блоке наблюдения ниже.",
    decisionDeclinedBadge: "Заявка отклонена",
    decisionDeclinedOverriddenBadge: "Заявка отклонена (пересмотрено владельцем)",
    decisionDeclinedDesc:
      "Заявка на вступление отклонена. Ознакомьтесь с указанной причиной и следующим шагом.",
    decisionCancelledBadge: "Заявка отменена",
    decisionCancelledDesc: "Заявка на доступ была отменена заявителем.",
    decisionExpiredBadge: "Срок заявки истёк",
    decisionExpiredDesc: "Срок действия заявки истёк. Начните новую попытку по актуальным правилам.",
    decisionReasonLabel: "Причина решения",
    decisionNextStepLabel: "Следующий шаг",
    decisionOperationLabel: "Связанная операция",
    decisionUpdatedAtLabel: "Решение обновлено (UTC)",
    nextStepAwaitingReviewer:
      "Ожидайте решения администратора или модератора. Статус обновится после рассмотрения заявки.",
    nextStepApprovedStrict:
      "Заявка одобрена. Ожидается синхронизация защищённого входа в Telegram (фактическое членство отслеживается отдельно ниже).",
    nextStepApprovedFlexible:
      "Заявка одобрена. Ожидается завершение гибкой синхронизации входа (фактическое членство в Telegram отслеживается отдельно ниже).",
    nextStepApprovedGeneric:
      "Заявка одобрена на сервере. Фактическое членство в Telegram подтверждается отдельной проверкой наблюдения ниже.",
    nextStepTelegramObserved:
      "Заявка одобрена, а фактическое присутствие в чате подтверждено наблюдением Telegram.",
    nextStepDeclined:
      "Ознакомьтесь с причиной отклонения. При необходимости свяжитесь с администрацией или подайте новую заявку.",
    nextStepCancelled:
      "Заявка отменена заявителем. Вы можете подать новую заявку на вступление.",
    nextStepExpired:
      "Срок рассмотрения заявки истёк. Начните новую попытку по актуальным правилам.",
    grantNoneBadge: "Нет выданного доступа (NONE)",
    grantNoneDesc: "Доступ никогда не выдаётся автоматически при отправке анкеты.",
    grantGrantedBadge: "Доступ выдан (GRANTED)",
    grantGrantedDesc:
      "Серверные гранты выданы. Фактическое членство в Telegram отслеживается отдельно и не считается подтверждённым до наблюдения.",
    grantRevokedBadge: "Доступ отозван (REVOKED)",
    grantRevokedDesc: "Выданные ранее гранты доступа были отозваны администратором.",
    grantExpiredBadge: "Срок доступа истёк (EXPIRED)",
    grantExpiredDesc: "Срок действия выданных грантов доступа истёк.",
    grantItemGranted: "Выдан (GRANTED)",
    grantItemRevoked: "Отозван (REVOKED)",
    grantItemExpired: "Истёк (EXPIRED)",
    grantStarterPinTitle: "Зафиксированная ревизия стартовой политики",
    grantStarterPinNote:
      "Стартовый набор зафиксирован на момент одобрения; будущие изменения политики не переписывают ваши стартовые гранты.",
    grantStarterRevisionLabel: "Ревизия",
    grantStarterCountLabel: "Стартовых пространств",
    grantPinnedAtLabel: "Зафиксировано (UTC)",
    grantObsPrefix: "Наблюдение Telegram",
    grantPolicyRevPrefix: "Политика рев.",
    obsUnknownBadge: "Неизвестно — не наблюдалось (UNKNOWN)",
    obsUnknownDesc:
      "Фактическое членство в Telegram ещё не подтверждено отдельной проверкой (одобрение заявки само по себе не означает подтверждение членства).",
    obsPresentBadge: "Подтверждено в чате (PRESENT)",
    obsPresentDesc: "Фактическое присутствие в чате подтверждено отдельным наблюдением Telegram.",
    obsAbsentBadge: "Нет в чате (ABSENT)",
    obsAbsentDesc: "По данным отдельного наблюдения пользователь не присутствует в чате.",
    opNoneBadge: "Нет операций (NONE)",
    opNoneDesc: "Никаких внешних действий в Telegram не выполнялось.",
    opLinkedDesc:
      "Связанная операция синхронизации решения зафиксирована в журнале операций сервера.",
    submissionIdLabel: "ID анкеты",
    versionLabel: "Версия",
    frozenFormVersionLabel: "Зафиксированная версия формы",
    frozenRulesVersionLabel: "Зафиксированная версия правил",
    rulesAcceptedLabel: "Правила приняты",
    submittedAtLabel: "Отправлено (UTC)",
    expiresAtLabel: "Действует до (UTC)",
    expiryReasonLabel: "Причина истечения",
    observedAtLabel: "Время наблюдения",
    notObservedValue: "Не наблюдалось",
    yesValue: "Да",
    noValue: "Нет",
    expiryReasonPolicyReplaced: "Правила сообщества были обязательно обновлены (POLICY_REPLACED)",
    expiryReasonTtlExpired: "Истёк срок хранения черновика 7 дней (TTL_EXPIRED)",
    lastCheckedLabel: "Серверная проверка",
  },
  en: {
    title: "Onboarding & Access Status",
    subtitle:
      "Authoritative server statuses separated across submission, admission decision, access grant, Telegram observation, and external operations.",
    recheckBtn: "Re-check status",
    recheckingBtn: "Re-checking…",
    recheckHint:
      "Re-checking performs a read-only server status lookup and never duplicates a submission.",
    loadingLabel: "Loading authoritative onboarding status…",
    backToHomeBtn: "Back to Community Home",
    actionStartBtn: "Start onboarding",
    actionResumeBtn: "Resume form",
    actionRestartBtn: "Start new attempt",
    communityLabel: "Community",
    rowSubmissionTitle: "1. Onboarding Submission",
    rowDecisionTitle: "2. Admission Decision",
    rowGrantTitle: "3. Community Access Grant",
    rowObservationTitle: "4. Telegram Membership Observation",
    rowOperationTitle: "5. External Operations",
    subNotStartedBadge: "Not started (NOT_STARTED)",
    subInProgressBadge: "In progress (IN_PROGRESS)",
    subSubmittedBadge: "Submitted (SUBMITTED)",
    subExpiredBadge: "Expired (EXPIRED)",
    subDeletionPendingBadge: "Deletion pending (DELETION_PENDING)",
    subDeletedBadge: "Deleted (DELETED)",
    subNotStartedDesc: "No onboarding attempt has been started in this community yet.",
    subInProgressDesc:
      "Your server-backed draft is active and bound to its frozen form and rules versions.",
    subSubmittedDesc:
      "Your submission is recorded as SUBMITTED on the server. Submitting the form does NOT approve access or issue a grant.",
    subExpiredDesc:
      "This onboarding attempt has expired and can no longer be edited. Start a fresh attempt against current published rules.",
    subDeletionPendingDesc:
      "Your source answer is hidden from active reads and analytics while awaiting restore-barrier confirmation. Operational identity and grants remain untouched.",
    subDeletedDesc:
      "Your source answer deletion is confirmed across privacy lanes. Operational identity and independent grants remain intact.",
    decisionNotIssuedBadge: "Decision not issued",
    decisionNotIssuedDesc:
      "No admission decision has been issued yet. Submitting your onboarding form automatically enqueues your request for review.",
    decisionPendingBadge: "Pending review",
    decisionPendingDesc:
      "Your request is queued for reviewer decision. Submitting the form does not grant access automatically.",
    decisionApprovedBadge: "Approved",
    decisionApprovedOverriddenBadge: "Approved (Owner override)",
    decisionApprovedDesc:
      "The server recorded an Approved decision. Actual Telegram chat membership is tracked independently in the observation row below.",
    decisionDeclinedBadge: "Declined",
    decisionDeclinedOverriddenBadge: "Declined (Owner override)",
    decisionDeclinedDesc:
      "Your admission request was declined. Review the stated reason and next step below.",
    decisionCancelledBadge: "Cancelled",
    decisionCancelledDesc: "This access request was cancelled by the applicant.",
    decisionExpiredBadge: "Expired",
    decisionExpiredDesc: "This access request has expired. Start a new attempt under current rules.",
    decisionReasonLabel: "Decision reason",
    decisionNextStepLabel: "Next step",
    decisionOperationLabel: "Linked operation",
    decisionUpdatedAtLabel: "Decision updated (UTC)",
    nextStepAwaitingReviewer:
      "Your request is in the decision queue. Once a reviewer decides, your status will update here.",
    nextStepApprovedStrict:
      "Request approved. Awaiting protected Telegram join synchronization (actual chat membership is tracked separately below).",
    nextStepApprovedFlexible:
      "Request approved. Awaiting flexible entry synchronization (actual Telegram membership is tracked separately below).",
    nextStepApprovedGeneric:
      "Request approved on the server. Actual Telegram chat membership is confirmed independently via observation below.",
    nextStepTelegramObserved:
      "Request approved and chat presence has been confirmed by separate Telegram observation.",
    nextStepDeclined:
      "Review the decline reason. If appropriate, contact moderators or submit a new application.",
    nextStepCancelled:
      "Request was cancelled by the applicant. You may submit a new access request at any time.",
    nextStepExpired:
      "This request expired. Start a fresh onboarding attempt under current published rules.",
    grantNoneBadge: "NONE",
    grantNoneDesc: "Community access is never auto-granted upon form submission.",
    grantGrantedBadge: "Granted (GRANTED)",
    grantGrantedDesc:
      "Server access grants have been issued. Actual Telegram membership is tracked independently and is never assumed confirmed before observation.",
    grantRevokedBadge: "Revoked (REVOKED)",
    grantRevokedDesc: "Previously issued access grants have been revoked.",
    grantExpiredBadge: "Expired (EXPIRED)",
    grantExpiredDesc: "Previously issued access grants have expired.",
    grantItemGranted: "Granted (GRANTED)",
    grantItemRevoked: "Revoked (REVOKED)",
    grantItemExpired: "Expired (EXPIRED)",
    grantStarterPinTitle: "Pinned Starter Policy Revision",
    grantStarterPinNote:
      "Your starter spaces were pinned at approval time; later policy revisions never rewrite existing pinned starter grants.",
    grantStarterRevisionLabel: "Revision",
    grantStarterCountLabel: "Starter spaces",
    grantPinnedAtLabel: "Pinned at (UTC)",
    grantObsPrefix: "Telegram observation",
    grantPolicyRevPrefix: "Policy rev.",
    obsUnknownBadge: "UNKNOWN",
    obsUnknownDesc:
      "Telegram chat membership has not yet been confirmed by a separate observation check (local approval never implies confirmed Telegram membership).",
    obsPresentBadge: "PRESENT",
    obsPresentDesc: "Telegram chat presence has been confirmed by an independent observation check.",
    obsAbsentBadge: "ABSENT",
    obsAbsentDesc: "Independent observation indicates the subject is currently absent from the chat.",
    opNoneBadge: "NONE",
    opNoneDesc: "No live Telegram effect executed.",
    opLinkedDesc:
      "A linked decision synchronization operation is recorded in the server operation ledger.",
    submissionIdLabel: "Submission ID",
    versionLabel: "Version",
    frozenFormVersionLabel: "Frozen form version",
    frozenRulesVersionLabel: "Frozen rules version",
    rulesAcceptedLabel: "Rules accepted",
    submittedAtLabel: "Submitted at (UTC)",
    expiresAtLabel: "Expires at (UTC)",
    expiryReasonLabel: "Expiry reason",
    observedAtLabel: "Observed at",
    notObservedValue: "Not observed",
    yesValue: "Yes",
    noValue: "No",
    expiryReasonPolicyReplaced: "Community rules were mandatorily replaced (POLICY_REPLACED)",
    expiryReasonTtlExpired: "7-day draft TTL expired (TTL_EXPIRED)",
    lastCheckedLabel: "Server check",
  },
};

function submissionStatusMeta(
  state: string,
  copy: StatusCopy,
): { tone: StatusTone; icon: string; label: string; description: string } {
  switch (state) {
    case "IN_PROGRESS":
      return {
        tone: "info",
        icon: "…",
        label: copy.subInProgressBadge,
        description: copy.subInProgressDesc,
      };
    case "SUBMITTED":
      // Deliberately info (never ok/"Approved"): SUBMITTED != APPROVED.
      return {
        tone: "info",
        icon: "i",
        label: copy.subSubmittedBadge,
        description: copy.subSubmittedDesc,
      };
    case "DELETION_PENDING":
      return {
        tone: "warn",
        icon: "!",
        label: copy.subDeletionPendingBadge,
        description: copy.subDeletionPendingDesc,
      };
    case "DELETED":
      return {
        tone: "neutral",
        icon: "•",
        label: copy.subDeletedBadge,
        description: copy.subDeletedDesc,
      };
    case "EXPIRED":
      return {
        tone: "danger",
        icon: "×",
        label: copy.subExpiredBadge,
        description: copy.subExpiredDesc,
      };
    case "NOT_STARTED":
    default:
      return {
        tone: "neutral",
        icon: "○",
        label: copy.subNotStartedBadge,
        description: copy.subNotStartedDesc,
      };
  }
}

function decisionStatusMeta(
  state: string | null,
  overridden: boolean,
  copy: StatusCopy,
): { tone: StatusTone; icon: string; label: string; description: string } {
  switch (state) {
    case "PENDING":
      return {
        tone: "warn",
        icon: "…",
        label: copy.decisionPendingBadge,
        description: copy.decisionPendingDesc,
      };
    case "APPROVED":
      return {
        tone: "ok",
        icon: "✓",
        label: overridden ? copy.decisionApprovedOverriddenBadge : copy.decisionApprovedBadge,
        description: copy.decisionApprovedDesc,
      };
    case "DECLINED":
      return {
        tone: "danger",
        icon: "×",
        label: overridden ? copy.decisionDeclinedOverriddenBadge : copy.decisionDeclinedBadge,
        description: copy.decisionDeclinedDesc,
      };
    case "CANCELLED":
      return {
        tone: "neutral",
        icon: "•",
        label: copy.decisionCancelledBadge,
        description: copy.decisionCancelledDesc,
      };
    case "EXPIRED":
      return {
        tone: "warn",
        icon: "!",
        label: copy.decisionExpiredBadge,
        description: copy.decisionExpiredDesc,
      };
    default:
      return {
        tone: "neutral",
        icon: "•",
        label: copy.decisionNotIssuedBadge,
        description: copy.decisionNotIssuedDesc,
      };
  }
}

function formatDecisionNextStep(code: string | null, copy: StatusCopy): string | null {
  if (!code) {
    return null;
  }
  switch (code.toUpperCase()) {
    case "AWAITING_REVIEWER_DECISION":
      return copy.nextStepAwaitingReviewer;
    case "APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC":
      return copy.nextStepApprovedStrict;
    case "APPROVED_AWAITING_FLEXIBLE_ENTRY_SYNC":
      return copy.nextStepApprovedFlexible;
    case "APPROVED_AWAITING_TELEGRAM_ENTRY_SYNC":
      return copy.nextStepApprovedGeneric;
    case "TELEGRAM_MEMBERSHIP_OBSERVED":
      return copy.nextStepTelegramObserved;
    case "DECLINED_REVIEW_REASON_OR_REAPPLY":
      return copy.nextStepDeclined;
    case "CANCELLED_BY_APPLICANT_SUBMIT_NEW_REQUEST":
      return copy.nextStepCancelled;
    case "EXPIRED_SUBMIT_NEW_ONBOARDING_REQUEST":
      return copy.nextStepExpired;
    default:
      return code;
  }
}

function grantStatusMeta(
  state: string,
  copy: StatusCopy,
): { tone: StatusTone; icon: string; label: string; description: string } {
  switch (state.toUpperCase()) {
    case "GRANTED":
    case "ACTIVE":
      return {
        tone: "ok",
        icon: "✓",
        label: copy.grantGrantedBadge,
        description: copy.grantGrantedDesc,
      };
    case "REVOKED":
      return {
        tone: "danger",
        icon: "×",
        label: copy.grantRevokedBadge,
        description: copy.grantRevokedDesc,
      };
    case "EXPIRED":
      return {
        tone: "warn",
        icon: "!",
        label: copy.grantExpiredBadge,
        description: copy.grantExpiredDesc,
      };
    case "NONE":
    default:
      return {
        tone: "neutral",
        icon: "•",
        label: state === "NONE" ? copy.grantNoneBadge : state,
        description: copy.grantNoneDesc,
      };
  }
}

function grantItemStateMeta(
  state: string,
  copy: StatusCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state.toUpperCase()) {
    case "GRANTED":
      return { tone: "ok", icon: "✓", label: copy.grantItemGranted };
    case "REVOKED":
      return { tone: "danger", icon: "×", label: copy.grantItemRevoked };
    case "EXPIRED":
      return { tone: "warn", icon: "!", label: copy.grantItemExpired };
    default:
      return { tone: "neutral", icon: "•", label: state };
  }
}

function observationMeta(
  state: string,
  copy: StatusCopy,
): { tone: StatusTone; icon: string; label: string; description: string } {
  switch (state) {
    case "PRESENT":
      return {
        tone: "ok",
        icon: "✓",
        label: copy.obsPresentBadge,
        description: copy.obsPresentDesc,
      };
    case "ABSENT":
      return {
        tone: "warn",
        icon: "!",
        label: copy.obsAbsentBadge,
        description: copy.obsAbsentDesc,
      };
    case "UNKNOWN":
    default:
      return {
        tone: "warn",
        icon: "?",
        label: state === "UNKNOWN" ? copy.obsUnknownBadge : state,
        description: copy.obsUnknownDesc,
      };
  }
}

function operationTone(state: string): StatusTone {
  switch (state) {
    case "CONFIRMED":
      return "ok";
    case "QUEUED":
    case "RUNNING":
      return "info";
    case "UNKNOWN":
    case "EXPIRED":
      return "warn";
    case "FAILED":
      return "danger";
    default:
      return "neutral";
  }
}

function formatExpiryReason(reason: string | null, copy: StatusCopy): string | null {
  if (!reason) {
    return null;
  }
  switch (reason.toUpperCase()) {
    case "POLICY_REPLACED":
      return copy.expiryReasonPolicyReplaced;
    case "TTL_EXPIRED":
      return copy.expiryReasonTtlExpired;
    default:
      return reason;
  }
}

/**
 * DEV-27/DEV-28 `ONB-STATUS` Onboarding Status Screen.
 *
 * Strictly separates submission, admission decision (Roadmap Task №25), access grant,
 * Telegram membership observation, and external operations. Integrates `SourceCorrectionPanel`
 * (`CR-05.source.read.v1`, `CR-13.submission.{correct,delete}.v1`, `CR-13.correction.read.v1`)
 * and passes live DEV-28 touch-history / reentry / deletion fields into `AttributionCaptureSummary`.
 */
export function OnboardingStatusView({
  communityId,
  tenantId,
  submissionId,
  attributionSlot,
  onStartOrResume,
  onBackToHome,
  onProjectionLoaded,
}: OnboardingStatusViewProps) {
  const { locale, formatUtcDateTime } = useI18n();
  const home = useHome();
  const copy = COPY[locale];

  const effectiveTenantId =
    tenantId ?? home.activeProjectId ?? home.homeContext?.active_project_id ?? "proj-alpha";

  const scope = useMemo<ScopeSelector>(
    () => ({ kind: "TENANT", tenant_id: effectiveTenantId }),
    [effectiveTenantId],
  );

  const [selfProjection, setSelfProjection] = useState<OnboardingSelfProjection | null>(null);
  const [rawProjectionResult, setRawProjectionResult] = useState<Record<string, unknown> | null>(
    null,
  );
  const [homeRead, setHomeRead] = useState<HomeReadResult | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [rechecking, setRechecking] = useState<boolean>(false);
  const [error, setError] = useState<ApiError | null>(null);
  const [lastCorrelationId, setLastCorrelationId] = useState<string | null>(null);

  const onProjectionLoadedRef = useRef(onProjectionLoaded);
  onProjectionLoadedRef.current = onProjectionLoaded;

  const loadStatus = useCallback(
    async (initialLoad: boolean) => {
      if (!communityId) {
        setLoading(false);
        return;
      }
      if (initialLoad) {
        setLoading(true);
      } else {
        setRechecking(true);
      }
      setError(null);
      try {
        const [projEnv, homeEnv] = await Promise.all([
          readOnboardingProjection({
            scope,
            view: "SELF",
            community_id: communityId,
            submission_id: submissionId ?? undefined,
          }),
          readCommunityHome(scope, communityId),
        ]);
        const selfData = projEnv.result.self ?? null;
        setSelfProjection(selfData);
        setRawProjectionResult(projEnv.result as unknown as Record<string, unknown>);
        setHomeRead(homeEnv.result);
        setLastCorrelationId(projEnv.correlation_id || homeEnv.correlation_id || null);
        try {
          onProjectionLoadedRef.current?.(selfData);
        } catch {
          // Ignore parent callback errors so authoritative readback remains visible.
        }
      } catch (err: unknown) {
        if (isApiError(err)) {
          setError(err);
        } else {
          setError({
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
        setRechecking(false);
      }
    },
    [communityId, scope, submissionId],
  );

  useEffect(() => {
    void loadStatus(true);
  }, [loadStatus]);

  const handleRecheck = useCallback(() => {
    void loadStatus(false);
  }, [loadStatus]);

  const dev28 = useMemo(() => extractDev28Fields(selfProjection), [selfProjection]);
  const dev30 = useMemo(
    () => extractDev30DecisionFields(selfProjection, rawProjectionResult),
    [selfProjection, rawProjectionResult],
  );
  const dev31 = useMemo(
    () => extractDev31GrantFields(selfProjection, rawProjectionResult),
    [selfProjection, rawProjectionResult],
  );
  const decisionMeta = decisionStatusMeta(dev30.decisionState, dev30.decisionOverridden, copy);
  const decisionNextStepText = formatDecisionNextStep(dev30.decisionNextStep, copy);

  const rawState: string =
    dev28.deletionState === "DELETION_PENDING" || dev28.deletionState === "DELETED"
      ? dev28.deletionState
      : (selfProjection?.state ?? homeRead?.onboarding.state ?? "NOT_STARTED");
  const subMeta = submissionStatusMeta(rawState, copy);

  const resolvedSubmissionId =
    selfProjection?.submission_id ?? homeRead?.onboarding.submission_id ?? submissionId ?? null;
  const expiryReasonText = formatExpiryReason(selfProjection?.expiry_reason ?? null, copy);

  const grantState = selfProjection?.grant_state ?? homeRead?.grant.state ?? "NONE";
  const grantMeta = grantStatusMeta(grantState, copy);
  // Telegram observation is strictly independent from local APPROVED decision state.
  const observationState =
    selfProjection?.membership_observation && selfProjection.membership_observation !== "UNKNOWN"
      ? selfProjection.membership_observation
      : (dev30.decisionTelegramObservation ??
        selfProjection?.membership_observation ??
        homeRead?.observation ??
        "UNKNOWN");
  const obsMeta = observationMeta(observationState, copy);
  const operationState = dev30.decisionOperationState ?? selfProjection?.operation_state ?? "NONE";
  const observedAt = homeRead?.observed_at ?? null;

  const isDeletedState = rawState === "DELETION_PENDING" || rawState === "DELETED";

  const actionButtonLabel =
    rawState === "IN_PROGRESS"
      ? copy.actionResumeBtn
      : rawState === "EXPIRED"
        ? copy.actionRestartBtn
        : copy.actionStartBtn;

  const enhancedAttributionNode = useMemo<ReactNode>(() => {
    const injectedProps: Partial<AttributionCaptureSummaryProps> = {
      touchHistory: dev28.touchHistory,
      firstTouch: dev28.firstTouch,
      lastTouch: dev28.lastTouch,
      confirmedEntryGeneration: dev28.confirmedEntryGeneration,
      reusedFromSubmissionId: dev28.reusedFromSubmissionId,
      deletionState: dev28.deletionState,
      state: rawState,
    };

    if (attributionSlot) {
      if (
        isValidElement<AttributionCaptureSummaryProps>(attributionSlot) &&
        attributionSlot.type === AttributionCaptureSummary
      ) {
        const el = attributionSlot as ReactElement<AttributionCaptureSummaryProps>;
        return cloneElement(el, {
          ...injectedProps,
          attribution: el.props.attribution ?? selfProjection?.attribution ?? null,
        });
      }
      return attributionSlot;
    }

    if (
      selfProjection?.attribution ||
      dev28.firstTouch ||
      dev28.lastTouch ||
      (dev28.touchHistory && dev28.touchHistory.length > 0)
    ) {
      return (
        <AttributionCaptureSummary
          attribution={selfProjection?.attribution ?? null}
          locale={locale}
          {...injectedProps}
        />
      );
    }
    return null;
  }, [attributionSlot, dev28, locale, rawState, selfProjection]);

  const monoStyle = {
    fontFamily: "var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace)",
    overflowWrap: "anywhere" as const,
  };

  return (
    <section data-s4r6=""
      className="stack-md"
      data-testid="onb-status-view"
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
          <div style={{ minWidth: 0, flex: "1 1 200px" }}>
            <h1 style={{ margin: 0, fontSize: "1.25rem", lineHeight: 1.3 }}>{copy.title}</h1>
            <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
              {copy.subtitle}
            </p>
            {homeRead && (
              <p className="text-muted" style={{ margin: "6px 0 0", fontSize: "0.8125rem" }}>
                {copy.communityLabel}: <strong>{homeRead.name}</strong> ({homeRead.community_id})
              </p>
            )}
          </div>

          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="onb-status-recheck-btn"
            disabled={loading || rechecking}
            onClick={handleRecheck}
            style={{ minHeight: "44px", minWidth: "44px", flexShrink: 0 }}
          >
            {rechecking ? copy.recheckingBtn : copy.recheckBtn}
          </button>
        </div>

        <p className="text-muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
          {copy.recheckHint}
        </p>
      </div>

      {error &&
        (error.offline || error.code === "NETWORK_OFFLINE" ? (
          <OfflineLimitedBanner
            onRetry={handleRecheck}
            retryLabel={copy.recheckBtn}
            testId="onb-status-offline"
          />
        ) : error.unknown || error.code === "UNKNOWN" ? (
          <UnknownOutcomeBanner
            operationLabel={copy.title}
            correlationId={error.correlation_id}
            onCheckState={handleRecheck}
            checkLabel={copy.recheckBtn}
            testId="onb-status-unknown"
          />
        ) : (
          <ErrorState
            code={error.code}
            correlationId={error.correlation_id}
            retryable={true}
            onRetry={handleRecheck}
            retryLabel={copy.recheckBtn}
            testId="onb-status-error"
          />
        ))}

      {loading ? (
        <LoadingState message={copy.loadingLabel} testId="onb-status-loading" />
      ) : (
        <>
          {/* Row 1: OnboardingSubmission */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowSubmissionTitle}</h2>
              <StatusBadge
                tone={subMeta.tone}
                icon={subMeta.icon}
                label={subMeta.label}
                testId="onb-status-submission-badge"
                role="status"
              />
            </div>

            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {subMeta.description}
            </p>

            {resolvedSubmissionId && (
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
                  <dt className="text-muted">{copy.submissionIdLabel}</dt>
                  <dd style={{ margin: 0, ...monoStyle }}>{resolvedSubmissionId}</dd>
                </div>
                {selfProjection?.version !== null && selfProjection?.version !== undefined && (
                  <div>
                    <dt className="text-muted">{copy.versionLabel}</dt>
                    <dd style={{ margin: 0, fontWeight: 600 }}>v{selfProjection.version}</dd>
                  </div>
                )}
                {selfProjection?.form_version !== null &&
                  selfProjection?.form_version !== undefined && (
                    <div>
                      <dt className="text-muted">{copy.frozenFormVersionLabel}</dt>
                      <dd style={{ margin: 0, fontWeight: 600 }}>v{selfProjection.form_version}</dd>
                    </div>
                  )}
                {selfProjection?.rules_version !== null &&
                  selfProjection?.rules_version !== undefined && (
                    <div>
                      <dt className="text-muted">{copy.frozenRulesVersionLabel}</dt>
                      <dd style={{ margin: 0, fontWeight: 600 }}>
                        v{selfProjection.rules_version}
                      </dd>
                    </div>
                  )}
                {selfProjection && (
                  <div>
                    <dt className="text-muted">{copy.rulesAcceptedLabel}</dt>
                    <dd style={{ margin: 0, fontWeight: 600 }}>
                      {selfProjection.accepted_rules ? copy.yesValue : copy.noValue}
                    </dd>
                  </div>
                )}
                {selfProjection?.submitted_at && (
                  <div>
                    <dt className="text-muted">{copy.submittedAtLabel}</dt>
                    <dd style={{ margin: 0 }}>
                      {formatUtcDateTime(selfProjection.submitted_at)}
                    </dd>
                  </div>
                )}
                {!selfProjection?.submitted_at && selfProjection?.expires_at && (
                  <div>
                    <dt className="text-muted">{copy.expiresAtLabel}</dt>
                    <dd style={{ margin: 0 }}>{formatUtcDateTime(selfProjection.expires_at)}</dd>
                  </div>
                )}
                {expiryReasonText && (
                  <div>
                    <dt className="text-muted">{copy.expiryReasonLabel}</dt>
                    <dd style={{ margin: 0, color: "var(--tone-danger-ink, #B91C1C)" }}>
                      {expiryReasonText}
                    </dd>
                  </div>
                )}
              </dl>
            )}
          </div>

          {/* Row 2: Admission Decision (DEV-30 Live Server State) */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowDecisionTitle}</h2>
              <StatusBadge
                tone={decisionMeta.tone}
                icon={decisionMeta.icon}
                label={decisionMeta.label}
                testId="onb-status-decision-badge"
                role="status"
              />
            </div>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {decisionMeta.description}
            </p>
            {(dev30.decisionReason ||
              decisionNextStepText ||
              dev30.decisionOperationState ||
              dev30.decisionUpdatedAt) && (
              <dl
                style={{
                  margin: 0,
                  display: "grid",
                  gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))",
                  gap: "8px",
                  fontSize: "0.875rem",
                }}
              >
                {dev30.decisionReason && (
                  <div data-testid="onb-status-decision-reason">
                    <dt className="text-muted">{copy.decisionReasonLabel}</dt>
                    <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{dev30.decisionReason}</dd>
                  </div>
                )}
                {decisionNextStepText && (
                  <div data-testid="onb-status-decision-next-step">
                    <dt className="text-muted">{copy.decisionNextStepLabel}</dt>
                    <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{decisionNextStepText}</dd>
                  </div>
                )}
                {dev30.decisionOperationState && (
                  <div data-testid="onb-status-decision-operation">
                    <dt className="text-muted">{copy.decisionOperationLabel}</dt>
                    <dd style={{ margin: 0, fontWeight: 600 }}>{dev30.decisionOperationState}</dd>
                  </div>
                )}
                {dev30.decisionUpdatedAt && (
                  <div>
                    <dt className="text-muted">{copy.decisionUpdatedAtLabel}</dt>
                    <dd style={{ margin: 0 }}>{formatUtcDateTime(dev30.decisionUpdatedAt)}</dd>
                  </div>
                )}
              </dl>
            )}
          </div>

          {/* Row 3: AccessGrant */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowGrantTitle}</h2>
              <StatusBadge
                tone={grantMeta.tone}
                icon={grantMeta.icon}
                label={grantMeta.label}
                testId="onb-status-grant-badge"
                role="status"
              />
            </div>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {grantMeta.description}
            </p>

            {dev31.starterPolicyPin && (
              <div
                className="card-subtle stack-xs"
                data-testid="onboarding-starter-pin"
                style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
              >
                <strong className="text-xs">{copy.grantStarterPinTitle}</strong>
                <div className="text-xs" style={{ overflowWrap: "anywhere" }}>
                  {copy.grantStarterRevisionLabel}:{" "}
                  <strong>v{dev31.starterPolicyPin.policy_revision}</strong> (
                  {dev31.starterPolicyPin.policy_id}) · {copy.grantStarterCountLabel}:{" "}
                  <strong>{dev31.starterPolicyPin.granted_resource_ids.length}</strong>
                  {dev31.starterPolicyPin.pinned_at && (
                    <>
                      {" · "}
                      {copy.grantPinnedAtLabel}:{" "}
                      {formatUtcDateTime(dev31.starterPolicyPin.pinned_at)}
                    </>
                  )}
                </div>
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.grantStarterPinNote}
                </p>
              </div>
            )}

            {!dev31.starterPolicyPin &&
              dev31.initialSpacesSummary &&
              dev31.initialSpacesSummary.policy_revision !== null && (
                <div
                  className="card-subtle stack-xs"
                  data-testid="onboarding-starter-pin"
                  style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
                >
                  <strong className="text-xs">{copy.grantStarterPinTitle}</strong>
                  <div className="text-xs" style={{ overflowWrap: "anywhere" }}>
                    {copy.grantStarterRevisionLabel}:{" "}
                    <strong>v{dev31.initialSpacesSummary.policy_revision}</strong>
                    {dev31.initialSpacesSummary.policy_id
                      ? ` (${dev31.initialSpacesSummary.policy_id})`
                      : ""}{" "}
                    · {copy.grantStarterCountLabel}:{" "}
                    <strong>{dev31.initialSpacesSummary.starter_count}</strong>
                  </div>
                </div>
              )}

            {dev31.accessGrants.length > 0 && (
              <ul
                data-testid="onboarding-grants-list"
                className="s4r6-list"
                style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
              >
                {dev31.accessGrants.map((g) => {
                  const itemMeta = grantItemStateMeta(g.state, copy);
                  const itemObsMeta = observationMeta(g.observation_state, copy);
                  return (
                    <li
                      key={g.grant_id}
                      className="card-subtle stack-xs"
                      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
                    >
                      <div
                        style={{
                          display: "flex",
                          flexWrap: "wrap",
                          alignItems: "center",
                          justifyContent: "space-between",
                          gap: "8px",
                          minWidth: 0,
                        }}
                      >
                        <strong className="text-sm" style={{ overflowWrap: "anywhere" }}>
                          {g.resource_name}
                        </strong>
                        <StatusBadge
                          tone={itemMeta.tone}
                          icon={itemMeta.icon}
                          label={itemMeta.label}
                          role="status"
                        />
                      </div>
                      <div
                        style={{
                          display: "flex",
                          flexWrap: "wrap",
                          alignItems: "center",
                          gap: "8px",
                          minWidth: 0,
                        }}
                      >
                        <StatusBadge
                          tone={itemObsMeta.tone}
                          icon={itemObsMeta.icon}
                          label={`${copy.grantObsPrefix}: ${itemObsMeta.label}`}
                        />
                        {g.source_policy_revision !== null && (
                          <StatusBadge
                            tone="neutral"
                            icon="•"
                            label={`${copy.grantPolicyRevPrefix} ${g.source_policy_revision}`}
                          />
                        )}
                      </div>
                      {g.reason && (
                        <p
                          className="text-xs text-muted"
                          style={{ margin: 0, overflowWrap: "anywhere" }}
                        >
                          {g.reason}
                        </p>
                      )}
                    </li>
                  );
                })}
              </ul>
            )}
          </div>

          {/* Row 4: TelegramMembershipObservation */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowObservationTitle}</h2>
              <StatusBadge
                tone={obsMeta.tone}
                icon={obsMeta.icon}
                label={obsMeta.label}
                testId="onb-status-observation-badge"
                role="status"
              />
            </div>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {obsMeta.description}
            </p>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
              {copy.observedAtLabel}:{" "}
              {observedAt ? formatUtcDateTime(observedAt) : copy.notObservedValue}
            </p>
          </div>

          {/* Row 5: Operation */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowOperationTitle}</h2>
              <StatusBadge
                tone={operationTone(operationState)}
                icon={operationState === "NONE" ? "•" : "i"}
                label={operationState === "NONE" ? copy.opNoneBadge : operationState}
                testId="onb-status-operation-badge"
                role="status"
              />
            </div>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {operationState === "NONE" ? copy.opNoneDesc : copy.opLinkedDesc}
            </p>
          </div>

          {/* DEV-28 Individual Source Read, Correction & Privacy Deletion */}
          {resolvedSubmissionId && (
            <SourceCorrectionPanel
              tenantId={effectiveTenantId}
              communityId={communityId}
              submissionId={resolvedSubmissionId}
              submissionVersion={selfProjection?.version ?? null}
              formId={selfProjection?.form_id ?? null}
              formVersion={selfProjection?.form_version ?? null}
              state={rawState}
              reusedFromSubmissionId={dev28.reusedFromSubmissionId}
              deletionState={dev28.deletionState}
              correctionId={dev28.correctionId}
              correctionState={dev28.correctionState}
              onMutated={handleRecheck}
            />
          )}

          {/* Attribution & Touch History Summary */}
          {enhancedAttributionNode && (
            <div className="stack-sm" data-testid="onb-status-attribution-slot">
              {enhancedAttributionNode}
            </div>
          )}

          {/* Action footer & correlation readback */}
          <div
            style={{
              display: "flex",
              flexWrap: "wrap",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "8px",
              minWidth: 0,
            }}
          >
            <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
              {onStartOrResume && rawState !== "SUBMITTED" && !isDeletedState && (
                <button
                  type="button"
                  className="btn btn-primary touch-target"
                  data-testid="onb-status-action-btn"
                  onClick={onStartOrResume}
                  style={{ minHeight: "44px", minWidth: "44px" }}
                >
                  {actionButtonLabel}
                </button>
              )}
              {onBackToHome && (
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="onb-status-back-btn"
                  onClick={onBackToHome}
                  style={{ minHeight: "44px", minWidth: "44px" }}
                >
                  {copy.backToHomeBtn}
                </button>
              )}
            </div>

            {lastCorrelationId && (
              <span className="text-muted" style={{ fontSize: "0.75rem", ...monoStyle }}>
                {copy.lastCheckedLabel}: {lastCorrelationId}
              </span>
            )}
          </div>
        </>
      )}
    </section>
  );
}

export default OnboardingStatusView;
