/**
 * DEV-26 Wave 2 (S3): Team, Invitations & Scoped Grants screen (`FC-TEAM-INVITE`, `FC-TEAM-GRANT`).
 *
 * Security & Domain Invariants:
 * - Role labels (`OWNER`/`ADMIN`/`MODERATOR`/`MEMBER`) are presentation labels ONLY and never
 *   grant capabilities by themselves.
 * - `PENDING` invitations grant ZERO active capabilities until explicit recipient acceptance
 *   (`CR-12.capability.accept.v1`).
 * - Active Members & Grants are rendered in a dedicated section structurally separated from
 *   Pending / Accepted / Revoked / Expired Invitations.
 * - Delegation subset enforcement is server-authoritative: over-delegation attempts are sent
 *   honestly to `CR-12.capability.invite.v1` and surface the server's `403 FORBIDDEN` +
 *   `correlation_id` without faking success.
 * - Sensitive mutations (`invite`, `revoke`) require a fresh single-use tenant `StepUpProof`
 *   from `StepUpPanel`; `proofId` is kept strictly in component memory and cleared immediately
 *   after single-use consumption (zero browser Web Storage or URL query secrets).
 * - Team capability delegation / owner-transfer is explicitly distinguished from bot binding
 *   transfer.
 */
import { useCallback, useEffect, useId, useMemo, useRef, useState, type FormEvent } from "react";
import { useSession } from "../state/sessionContext";
import { TeamPersonal } from "./TeamPersonal";
import { isApiError } from "../api/client";
import {
  acceptCapability,
  inviteCapability,
  listTeam,
  revokeCapability,
  type ManagementPanelContext,
} from "../api/management";
import type {
  ApiError,
  TeamInvitationItem,
  TeamListResult,
  TeamMemberGrantItem,
  TeamMemberItem,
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
import { formatUtcDateTime, translateErrorCode, useI18n, type Locale } from "../i18n";

export interface TeamViewProps extends Partial<Omit<ManagementPanelContext, "tenantId">> {
  readonly tenantId: string;
  readonly currentSubjectId?: string | null;
  readonly onBackHome?: () => void;
}

type InviteRoleOption = "MEMBER" | "MODERATOR" | "ADMIN";
type LoadPhase = "LOADING" | "READY" | "ERROR";
type StepUpCommandId = "CR-12.capability.invite.v1" | "CR-12.capability.revoke.v1";

interface BoundStepUpProof {
  readonly proof: StepUpReadyPayload;
  readonly commandId: StepUpCommandId;
  readonly targetId: string | null;
}

interface RevokeTargetOption {
  readonly id: string;
  readonly kind: "CAPABILITY" | "INVITATION";
  readonly label: string;
}

interface MutationFeedback {
  readonly kind: "SUCCESS" | "ERROR" | "OFFLINE" | "UNKNOWN";
  readonly title: string;
  readonly detail?: string;
  readonly code?: string | null;
  readonly correlationId?: string | null;
}

type InspectTarget =
  | { readonly kind: "MEMBER"; readonly member: TeamMemberItem }
  | { readonly kind: "INVITATION"; readonly invitation: TeamInvitationItem };

const CANONICAL_CAPABILITIES: readonly string[] = [
  "project.read",
  "team.read",
  "capability.delegate",
  "binding.read",
  "binding.manage",
  "binding.custody.status.read",
  "operation.read",
  "operation.self",
  "form.publish",
  "access.manage",
  "moderation.restrict",
  "ticket.read",
  "diagnostics.read",
];

const RECIPIENT_PRESETS: readonly string[] = [
  "subj-dev26-invitee",
  "subj-dev26-approver",
  "subj-dev25-member",
  "subj-dev25-mod",
];

const ROLE_OPTIONS: readonly InviteRoleOption[] = ["MEMBER", "MODERATOR", "ADMIN"];

interface TeamCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly backBtn: string;
  readonly refreshBtn: string;
  readonly refreshingBtn: string;
  readonly tenantLabel: string;
  readonly communityLabel: string;
  readonly loadingTeam: string;
  readonly loadingDetail: string;
  readonly teamReadForbiddenHint: string;
  readonly emptyWorkspaceTitle: string;
  readonly emptyWorkspaceBody: string;
  readonly noticesHeading: string;
  readonly roleNonAuthorityNotice: string;
  readonly pendingZeroCapNotice: string;
  readonly bindingSeparationNotice: string;
  readonly membersSectionTitle: string;
  readonly membersSectionDesc: string;
  readonly membersEmptyTitle: string;
  readonly membersEmptyBody: string;
  readonly memberSubjectLabel: string;
  readonly roleLabelField: string;
  readonly roleLabelOnlyTag: string;
  readonly capabilitiesLabel: string;
  readonly noCapabilitiesText: string;
  readonly scopeLabel: string;
  readonly scopeTenantWide: string;
  readonly scopeResourcePrefix: string;
  readonly versionLabel: string;
  readonly grantIdLabel: string;
  readonly delegableYes: string;
  readonly delegableNo: string;
  readonly revokeGrantBtn: string;
  readonly revokingBtn: string;
  readonly revokeNeedsStepUpHint: string;
  readonly detailsBtn: string;
  readonly invitationsSectionTitle: string;
  readonly invitationsSectionDesc: string;
  readonly invitationsEmptyTitle: string;
  readonly invitationsEmptyBody: string;
  readonly pendingCountLabel: string;
  readonly acceptedCountLabel: string;
  readonly closedCountLabel: string;
  readonly invitationIdLabel: string;
  readonly recipientLabel: string;
  readonly inviterLabel: string;
  readonly expiresAtLabel: string;
  readonly requestedCapsLabel: string;
  readonly pendingZeroCapBadgeDetail: string;
  readonly acceptInvitationBtn: string;
  readonly acceptingBtn: string;
  readonly acceptRecipientOnlyNote: string;
  readonly revokeInvitationBtn: string;
  readonly invitationStatusLabels: Record<"PENDING" | "ACCEPTED" | "REVOKED" | "EXPIRED", string>;
  readonly memberStateActive: string;
  readonly stepUpSectionTitle: string;
  readonly stepUpSectionDesc: string;
  readonly stepUpActionLabel: string;
  readonly stepUpActionInviteOption: string;
  readonly stepUpActionRevokeOption: string;
  readonly stepUpTargetLabel: string;
  readonly stepUpTargetEmptyOption: string;
  readonly stepUpTargetGrantPrefix: string;
  readonly stepUpTargetInvPrefix: string;
  readonly stepUpBoundCommandLabel: string;
  readonly stepUpBoundTargetLabel: string;
  readonly activeProofBadge: string;
  readonly activeProofExpires: string;
  readonly noActiveProofHint: string;
  readonly revokeReasonLabel: string;
  readonly revokeReasonDefault: string;
  readonly revokeReasonHint: string;
  readonly createInviteTitle: string;
  readonly createInviteDesc: string;
  readonly recipientInputLabel: string;
  readonly recipientPlaceholder: string;
  readonly recipientPresetsLabel: string;
  readonly roleSelectLabel: string;
  readonly roleSelectHint: string;
  readonly capabilitiesSelectLabel: string;
  readonly capabilitiesSelectHint: string;
  readonly capHeldTag: string;
  readonly capOutsideGrantTag: string;
  readonly resourceInputLabel: string;
  readonly resourcePlaceholder: string;
  readonly expiresInputLabel: string;
  readonly expiresPlaceholder: string;
  readonly submitInviteBtn: string;
  readonly submittingInviteBtn: string;
  readonly selectCapRequiredHint: string;
  readonly inviteSuccessTitle: string;
  readonly inviteSuccessDetail: (id: string, recipient: string) => string;
  readonly acceptSuccessTitle: string;
  readonly acceptSuccessDetail: (grantId: string) => string;
  readonly revokeGrantSuccessTitle: string;
  readonly revokeGrantSuccessDetail: (id: string) => string;
  readonly revokeInvSuccessTitle: string;
  readonly revokeInvSuccessDetail: (id: string) => string;
  readonly serverCodeLabel: string;
  readonly correlationIdLabel: string;
  readonly overDelegationHint: string;
  readonly versionConflictHint: string;
  readonly directAcceptTitle: string;
  readonly directAcceptDesc: string;
  readonly directAcceptIdLabel: string;
  readonly directAcceptIdPlaceholder: string;
  readonly directAcceptVersionLabel: string;
  readonly directAcceptBtn: string;
  readonly dialogMemberTitle: string;
  readonly dialogInvitationTitle: string;
  readonly dialogGrantsHeading: string;
  readonly dialogNoGrants: string;
  readonly dialogCloseBtn: string;
  readonly roleNames: Record<string, string>;
  readonly capDescriptions: Record<string, string>;
}

const COPY: Record<Locale, TeamCopy> = {
  ru: {
    title: "Команда, приглашения и делегирование прав",
    subtitle:
      "Раздельное управление активными правами участников и ожидающими приглашениями с проверкой на сервере.",
    backBtn: "На главную",
    refreshBtn: "Обновить",
    refreshingBtn: "Обновление…",
    tenantLabel: "Проект (tenant)",
    communityLabel: "Сообщество",
    loadingTeam: "Загрузка состава команды и приглашений…",
    loadingDetail: "Запрос актуального состояния прав на сервере (CR-12.team.list.v1).",
    teamReadForbiddenHint:
      "У текущей сессии нет серверного права team.read для просмотра команды. Отображается честный отказ сервера (403 FORBIDDEN).",
    emptyWorkspaceTitle: "Пока нет участников и приглашений",
    emptyWorkspaceBody:
      "Для этого проекта ещё не выданы права и не созданы приглашения. Вы можете создать первое приглашение ниже.",
    noticesHeading: "Инварианты полномочий",
    roleNonAuthorityNotice:
      "Метки ролей (OWNER / ADMIN / MODERATOR / MEMBER) служат только для отображения и сами по себе НЕ предоставляют прав (capabilities).",
    pendingZeroCapNotice:
      "Приглашение в статусе PENDING даёт ноль активных прав до явного подтверждения (accept) со стороны получателя.",
    bindingSeparationNotice:
      "Делегирование прав команды и передача владения проектом (owner-transfer) строго отделены от переноса привязки бота (bot binding transfer).",
    membersSectionTitle: "Активные участники и выданные права (Grants)",
    membersSectionDesc:
      "Только подтверждённые и действующие серверные права. Приглашения сюда не включаются до принятия получателем.",
    membersEmptyTitle: "Нет активных участников",
    membersEmptyBody: "Активных участников с действующими правами в проекте не найдено.",
    memberSubjectLabel: "Участник (subject_id)",
    roleLabelField: "Отображаемая роль",
    roleLabelOnlyTag: "только метка",
    capabilitiesLabel: "Активные права (capabilities)",
    noCapabilitiesText: "Нет активных прав",
    scopeLabel: "Область действия (scope)",
    scopeTenantWide: "Весь проект (TENANT)",
    scopeResourcePrefix: "Ресурс",
    versionLabel: "Версия",
    grantIdLabel: "ID гранта",
    delegableYes: "Делегируемый",
    delegableNo: "Не делегируемый",
    revokeGrantBtn: "Отозвать права",
    revokingBtn: "Отзыв…",
    revokeNeedsStepUpHint: "Для отзыва подтвердите одноразовый Step-Up ниже",
    detailsBtn: "Подробнее",
    invitationsSectionTitle: "Приглашения (PENDING / ACCEPTED / REVOKED / EXPIRED)",
    invitationsSectionDesc:
      "Отдельный журнал приглашений. Статус PENDING не равен выданным полномочиям.",
    invitationsEmptyTitle: "Приглашений пока нет",
    invitationsEmptyBody:
      "Создайте ограниченное приглашение в форме ниже после прохождения Step-Up подтверждения.",
    pendingCountLabel: "Ожидают принятия",
    acceptedCountLabel: "Приняты",
    closedCountLabel: "Отозваны / истекли",
    invitationIdLabel: "ID приглашения",
    recipientLabel: "Получатель",
    inviterLabel: "Инициатор",
    expiresAtLabel: "Истекает",
    requestedCapsLabel: "Предлагаемые права",
    pendingZeroCapBadgeDetail:
      "Ноль активных прав до явного принятия приглашения получателем",
    acceptInvitationBtn: "Принять приглашение",
    acceptingBtn: "Принятие…",
    acceptRecipientOnlyNote: "Принять может только указанный получатель",
    revokeInvitationBtn: "Отозвать приглашение",
    invitationStatusLabels: {
      PENDING: "Ожидает (PENDING — 0 прав)",
      ACCEPTED: "Принято (ACCEPTED)",
      REVOKED: "Отозвано (REVOKED)",
      EXPIRED: "Истекло (EXPIRED)",
    },
    memberStateActive: "Активен (ACTIVE)",
    stepUpSectionTitle: "Одноразовое Step-Up подтверждение и причина отзыва",
    stepUpSectionDesc:
      "Создание приглашения и отзыв гранта/приглашения требуют одноразового серверного StepUpProof, строго привязанного к команде и цели (в памяти, без записи в хранилище браузера).",
    stepUpActionLabel: "Целевая операция Step-Up",
    stepUpActionInviteOption: "Создать приглашение (CR-12.capability.invite.v1)",
    stepUpActionRevokeOption: "Отозвать грант / приглашение (CR-12.capability.revoke.v1)",
    stepUpTargetLabel: "Цель отзыва (grant_id / invitation_id)",
    stepUpTargetEmptyOption: "Нет активных грантов или приглашений для отзыва",
    stepUpTargetGrantPrefix: "Грант",
    stepUpTargetInvPrefix: "Приглашение",
    stepUpBoundCommandLabel: "Привязанная команда",
    stepUpBoundTargetLabel: "Привязанная цель",
    activeProofBadge: "Step-Up активен",
    activeProofExpires: "Действителен до",
    noActiveProofHint:
      "Пройдите Step-Up, чтобы разблокировать создание приглашения или один отзыв.",
    revokeReasonLabel: "Причина отзыва (передаётся в аудит)",
    revokeReasonDefault: "Отозвано администратором проекта",
    revokeReasonHint: "Непустая причина обязательна для CR-12.capability.revoke.v1.",
    createInviteTitle: "Создать приглашение (делегирование подмножества прав)",
    createInviteDesc:
      "Выберите получателя, отображаемую метку роли и точный набор отдельных прав. Сервер строго проверит, что вы делегируете только подмножество собственных прав.",
    recipientInputLabel: "Получатель (subject_id или selector)",
    recipientPlaceholder: "например, subj-dev26-invitee",
    recipientPresetsLabel: "Быстрый выбор",
    roleSelectLabel: "Отображаемая метка роли",
    roleSelectHint:
      "Метка роли используется только для интерфейса и не добавляет никаких прав без выбранных ниже capabilities.",
    capabilitiesSelectLabel: "Отдельные права для делегирования",
    capabilitiesSelectHint:
      "Вы можете выбрать любые права для честной проверки на сервере: при превышении ваших прав сервер вернёт 403 FORBIDDEN.",
    capHeldTag: "Есть у вас",
    capOutsideGrantTag: "Вне ваших прав (сервер вернёт 403)",
    resourceInputLabel: "Ограничение ресурсом resource_id (необязательно)",
    resourcePlaceholder: "Пусто = область всего проекта",
    expiresInputLabel: "Срок действия приглашения, сек (необязательно)",
    expiresPlaceholder: "86400 (от 60 до 604800)",
    submitInviteBtn: "Создать приглашение",
    submittingInviteBtn: "Создание…",
    selectCapRequiredHint: "Выберите хотя бы одно право (capability).",
    inviteSuccessTitle: "Приглашение создано (PENDING)",
    inviteSuccessDetail: (id, recipient) =>
      `Приглашение ${id} для ${recipient} ожидает принятия. Активные права ещё не выданы.`,
    acceptSuccessTitle: "Приглашение принято — грант активирован",
    acceptSuccessDetail: (grantId) =>
      `Выдан активный грант ${grantId}. Состав команды и полномочия обновлены с сервера.`,
    revokeGrantSuccessTitle: "Грант прав отозван",
    revokeGrantSuccessDetail: (id) =>
      `Грант ${id} переведён в статус REVOKED. Одноразовый Step-Up proof очищен.`,
    revokeInvSuccessTitle: "Приглашение отозвано",
    revokeInvSuccessDetail: (id) =>
      `Приглашение ${id} переведено в статус REVOKED. Одноразовый Step-Up proof очищен.`,
    serverCodeLabel: "Код ответа сервера",
    correlationIdLabel: "ID корреляции",
    overDelegationHint:
      "Сервер отклонил операцию (403 FORBIDDEN): недостаточно прав или попытка делегировать права вне вашего гранта.",
    versionConflictHint:
      "Обнаружен конфликт версий (409). Обновите список команды и повторите действие с актуальной версией.",
    directAcceptTitle: "Принять ожидающее приглашение по ID",
    directAcceptDesc:
      "Если у вашей сессии ещё нет права team.read, вы всё равно можете принять адресованное вам приглашение по его идентификатору.",
    directAcceptIdLabel: "ID приглашения",
    directAcceptIdPlaceholder: "inv-dev26-...",
    directAcceptVersionLabel: "Ожидаемая версия",
    directAcceptBtn: "Принять по ID",
    dialogMemberTitle: "Детали грантов участника",
    dialogInvitationTitle: "Детали приглашения",
    dialogGrantsHeading: "Активные гранты (grants)",
    dialogNoGrants: "Нет записей активных грантов.",
    dialogCloseBtn: "Закрыть",
    roleNames: {
      OWNER: "Владелец (OWNER)",
      ADMIN: "Администратор (ADMIN)",
      MODERATOR: "Модератор (MODERATOR)",
      MEMBER: "Участник (MEMBER)",
    },
    capDescriptions: {
      "project.read": "Чтение параметров проекта",
      "team.read": "Просмотр команды и приглашений",
      "capability.delegate": "Делегирование и отзыв прав",
      "binding.read": "Просмотр привязок бота",
      "binding.manage": "Управление привязками бота",
      "binding.custody.status.read": "Чтение безопасного статуса хранения токена",
      "operation.read": "Просмотр журнала операций проекта",
      "operation.self": "Просмотр собственных операций",
      "form.publish": "Публикация анкет онбординга",
      "access.manage": "Управление доступом участников",
      "moderation.restrict": "Ограничения и модерация",
      "ticket.read": "Чтение обращений поддержки",
      "diagnostics.read": "Чтение расширенной диагностики",
    },
  },
  en: {
    title: "Team, Invitations & Scoped Grants",
    subtitle:
      "Separated management of active member grants and pending invitations backed by live server authority.",
    backBtn: "Back to Home",
    refreshBtn: "Refresh",
    refreshingBtn: "Refreshing…",
    tenantLabel: "Project (tenant)",
    communityLabel: "Community",
    loadingTeam: "Loading team members and invitations…",
    loadingDetail: "Fetching live server authority projection (CR-12.team.list.v1).",
    teamReadForbiddenHint:
      "Your current session does not hold server capability team.read. Showing honest server denial (403 FORBIDDEN).",
    emptyWorkspaceTitle: "No team members or invitations yet",
    emptyWorkspaceBody:
      "No active grants or invitations exist for this project yet. You can create an invitation below.",
    noticesHeading: "Authority invariants",
    roleNonAuthorityNotice:
      "Role labels (OWNER / ADMIN / MODERATOR / MEMBER) are presentation labels only and do NOT grant capabilities by themselves.",
    pendingZeroCapNotice:
      "A PENDING invitation grants zero active capabilities until the designated recipient explicitly accepts it.",
    bindingSeparationNotice:
      "Team capability delegation and project owner-transfer are strictly separate from bot binding transfer.",
    membersSectionTitle: "Active Members & Grants",
    membersSectionDesc:
      "Only accepted, live server-backed grants. Pending invitations are never listed as active authority.",
    membersEmptyTitle: "No active members",
    membersEmptyBody: "No active members with live grants were returned for this project.",
    memberSubjectLabel: "Member (subject_id)",
    roleLabelField: "Role label",
    roleLabelOnlyTag: "label only",
    capabilitiesLabel: "Active capabilities",
    noCapabilitiesText: "No active capabilities",
    scopeLabel: "Scope",
    scopeTenantWide: "Whole project (TENANT)",
    scopeResourcePrefix: "Resource",
    versionLabel: "Version",
    grantIdLabel: "Grant ID",
    delegableYes: "Delegable",
    delegableNo: "Non-delegable",
    revokeGrantBtn: "Revoke grant",
    revokingBtn: "Revoking…",
    revokeNeedsStepUpHint: "Complete a single-use Step-Up below to enable revocation",
    detailsBtn: "Details",
    invitationsSectionTitle: "Invitations (PENDING / ACCEPTED / REVOKED / EXPIRED)",
    invitationsSectionDesc:
      "Dedicated invitation ledger. PENDING invitations carry zero active capabilities until accepted.",
    invitationsEmptyTitle: "No invitations yet",
    invitationsEmptyBody:
      "Create a scoped invitation below after minting a single-use Step-Up proof.",
    pendingCountLabel: "Pending",
    acceptedCountLabel: "Accepted",
    closedCountLabel: "Revoked / Expired",
    invitationIdLabel: "Invitation ID",
    recipientLabel: "Recipient",
    inviterLabel: "Inviter",
    expiresAtLabel: "Expires at",
    requestedCapsLabel: "Offered capabilities",
    pendingZeroCapBadgeDetail:
      "Zero active capability until explicit recipient acceptance",
    acceptInvitationBtn: "Accept invitation",
    acceptingBtn: "Accepting…",
    acceptRecipientOnlyNote: "Only the designated recipient may accept",
    revokeInvitationBtn: "Revoke invitation",
    invitationStatusLabels: {
      PENDING: "Pending (PENDING — 0 caps)",
      ACCEPTED: "Accepted (ACCEPTED)",
      REVOKED: "Revoked (REVOKED)",
      EXPIRED: "Expired (EXPIRED)",
    },
    memberStateActive: "Active (ACTIVE)",
    stepUpSectionTitle: "Single-Use Step-Up Proof & Revocation Reason",
    stepUpSectionDesc:
      "Creating an invitation or revoking a grant/invitation requires a fresh single-use tenant StepUpProof strictly bound to the exact command and target, held in memory only.",
    stepUpActionLabel: "Step-Up target action",
    stepUpActionInviteOption: "Create invitation (CR-12.capability.invite.v1)",
    stepUpActionRevokeOption: "Revoke grant / invitation (CR-12.capability.revoke.v1)",
    stepUpTargetLabel: "Revocation target (grant_id / invitation_id)",
    stepUpTargetEmptyOption: "No active grants or invitations available to revoke",
    stepUpTargetGrantPrefix: "Grant",
    stepUpTargetInvPrefix: "Invitation",
    stepUpBoundCommandLabel: "Bound command",
    stepUpBoundTargetLabel: "Bound target",
    activeProofBadge: "Step-Up ready",
    activeProofExpires: "Valid until",
    noActiveProofHint:
      "Complete Step-Up verification to unlock creating an invitation or one revocation.",
    revokeReasonLabel: "Revocation reason (audit trail)",
    revokeReasonDefault: "Revoked by tenant administrator",
    revokeReasonHint: "A non-empty reason is required by CR-12.capability.revoke.v1.",
    createInviteTitle: "Create Invitation (Delegation Subset)",
    createInviteDesc:
      "Select a recipient, presentation role label, and individual capabilities. The server enforces strict subset delegation against your live capabilities.",
    recipientInputLabel: "Recipient (subject_id or selector)",
    recipientPlaceholder: "e.g. subj-dev26-invitee",
    recipientPresetsLabel: "Quick presets",
    roleSelectLabel: "Presentation role label",
    roleSelectHint:
      "Role labels are presentation-only and never grant capabilities beyond the checkboxes selected below.",
    capabilitiesSelectLabel: "Individual capabilities to delegate",
    capabilitiesSelectHint:
      "All known capabilities are selectable so exceeding your own grant can be tested honestly (server returns 403 FORBIDDEN).",
    capHeldTag: "Held by you",
    capOutsideGrantTag: "Outside your grant (server returns 403)",
    resourceInputLabel: "Optional resource_id scope",
    resourcePlaceholder: "Blank = tenant-wide scope",
    expiresInputLabel: "Optional expiry in seconds",
    expiresPlaceholder: "86400 (clamped 60..604800)",
    submitInviteBtn: "Create invitation",
    submittingInviteBtn: "Creating…",
    selectCapRequiredHint: "Select at least one capability.",
    inviteSuccessTitle: "Invitation created (PENDING)",
    inviteSuccessDetail: (id, recipient) =>
      `Invitation ${id} for ${recipient} is PENDING. Zero active capabilities are granted until acceptance.`,
    acceptSuccessTitle: "Invitation accepted — grant active",
    acceptSuccessDetail: (grantId) =>
      `Active grant ${grantId} persisted. Team projection and session authority refreshed from server.`,
    revokeGrantSuccessTitle: "Capability grant revoked",
    revokeGrantSuccessDetail: (id) =>
      `Grant ${id} transitioned to REVOKED. Single-use Step-Up proof cleared.`,
    revokeInvSuccessTitle: "Invitation revoked",
    revokeInvSuccessDetail: (id) =>
      `Invitation ${id} transitioned to REVOKED. Single-use Step-Up proof cleared.`,
    serverCodeLabel: "Server code",
    correlationIdLabel: "Correlation ID",
    overDelegationHint:
      "Server rejected this request (403 FORBIDDEN): missing delegation capability or requested capabilities exceed delegator's live grant.",
    versionConflictHint:
      "Version conflict (409) detected. Refresh the team list and retry with the latest version.",
    directAcceptTitle: "Accept Pending Invitation by ID",
    directAcceptDesc:
      "If your session does not yet have team.read, you can still accept a pending invitation addressed to you by entering its invitation ID.",
    directAcceptIdLabel: "Invitation ID",
    directAcceptIdPlaceholder: "inv-dev26-...",
    directAcceptVersionLabel: "Expected version",
    directAcceptBtn: "Accept by ID",
    dialogMemberTitle: "Member Grant Details",
    dialogInvitationTitle: "Invitation Details",
    dialogGrantsHeading: "Active grants",
    dialogNoGrants: "No active grant records.",
    dialogCloseBtn: "Close",
    roleNames: {
      OWNER: "Owner (OWNER)",
      ADMIN: "Admin (ADMIN)",
      MODERATOR: "Moderator (MODERATOR)",
      MEMBER: "Member (MEMBER)",
    },
    capDescriptions: {
      "project.read": "Read project configuration",
      "team.read": "List team members and invitations",
      "capability.delegate": "Delegate and revoke capabilities",
      "binding.read": "View bot bindings",
      "binding.manage": "Manage bot binding lifecycle",
      "binding.custody.status.read": "Read safe custody receipt status",
      "operation.read": "View scoped project operation log",
      "operation.self": "View own operations",
      "form.publish": "Publish onboarding forms",
      "access.manage": "Manage community access grants",
      "moderation.restrict": "Apply moderation restrictions",
      "ticket.read": "Read support tickets",
      "diagnostics.read": "Read extended diagnostics",
    },
  },
};

function invitationBadgeMeta(
  state: string,
  copy: TeamCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state.toUpperCase()) {
    case "PENDING":
      return { tone: "warn", icon: "!", label: copy.invitationStatusLabels.PENDING };
    case "ACCEPTED":
      return { tone: "ok", icon: "✓", label: copy.invitationStatusLabels.ACCEPTED };
    case "REVOKED":
      return { tone: "danger", icon: "×", label: copy.invitationStatusLabels.REVOKED };
    case "EXPIRED":
      return { tone: "neutral", icon: "•", label: copy.invitationStatusLabels.EXPIRED };
    default:
      return { tone: "neutral", icon: "•", label: state };
  }
}

function formatScopeLabel(resourceId: string | null | undefined, copy: TeamCopy): string {
  if (resourceId && resourceId.trim().length > 0) {
    return `${copy.scopeResourcePrefix}: ${resourceId}`;
  }
  return copy.scopeTenantWide;
}

function toMutationErrorFeedback(
  err: unknown,
  locale: Locale,
  copy: TeamCopy,
): MutationFeedback {
  if (isApiError(err)) {
    if (err.unknown) {
      return {
        kind: "UNKNOWN",
        title: translateErrorCode("UNKNOWN", locale),
        code: "UNKNOWN",
        correlationId: err.correlation_id,
      };
    }
    if (err.offline) {
      return {
        kind: "OFFLINE",
        title: translateErrorCode("NETWORK_OFFLINE", locale),
        code: "NETWORK_OFFLINE",
        correlationId: err.correlation_id,
      };
    }
    const normalizedCode = err.code.toUpperCase();
    let detail = `${copy.serverCodeLabel}: ${normalizedCode}`;
    if (normalizedCode === "FORBIDDEN") {
      detail = `${copy.overDelegationHint} (${copy.serverCodeLabel}: ${normalizedCode})`;
    } else if (normalizedCode === "VERSION_CONFLICT") {
      detail = `${copy.versionConflictHint} (${copy.serverCodeLabel}: ${normalizedCode})`;
    }
    return {
      kind: "ERROR",
      title: translateErrorCode(err.code, locale),
      detail,
      code: err.code,
      correlationId: err.correlation_id,
    };
  }
  return {
    kind: "ERROR",
    title: translateErrorCode("DEFAULT", locale),
    code: "DEFAULT",
    correlationId: null,
  };
}

export function TeamView(props: TeamViewProps) {
  const session = useSession();
  if (session.operatorUI && props.tenantId.startsWith("ft-project-")) {
    return (
      <TeamPersonal
        key={JSON.stringify([session.sessionKey, props.tenantId, props.currentSubjectId])}
        {...props}
      />
    );
  }
  return <StandardTeam {...props} />;
}

function StandardTeam({
  tenantId,
  communityId,
  locale: localeProp,
  currentSubjectId = null,
  onAuthorityRefresh,
  onNavigate,
  onBackHome,
}: TeamViewProps) {
  const { locale: i18nLocale } = useI18n();
  const effectiveLocale: Locale = localeProp ?? i18nLocale;
  const copy = COPY[effectiveLocale];

  const headingId = useId();
  const recipientFieldId = useId();
  const roleFieldId = useId();
  const resourceFieldId = useId();
  const expiresFieldId = useId();
  const revokeReasonFieldId = useId();
  const stepUpActionFieldId = useId();
  const stepUpTargetFieldId = useId();
  const directAcceptFieldId = useId();
  const directAcceptVerFieldId = useId();

  const [loadPhase, setLoadPhase] = useState<LoadPhase>("LOADING");
  const [teamData, setTeamData] = useState<TeamListResult | null>(null);
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [refreshing, setRefreshing] = useState<boolean>(false);

  const [stepUpCommandId, setStepUpCommandId] = useState<StepUpCommandId>(
    "CR-12.capability.invite.v1",
  );
  const [stepUpTargetGrantId, setStepUpTargetGrantId] = useState<string>("");
  const [boundStepUp, setBoundStepUp] = useState<BoundStepUpProof | null>(null);
  const [stepUpKey, setStepUpKey] = useState<number>(0);

  const [recipientSelector, setRecipientSelector] = useState<string>("subj-dev26-invitee");
  const [inviteRole, setInviteRole] = useState<InviteRoleOption>("MEMBER");
  const [selectedCaps, setSelectedCaps] = useState<readonly string[]>([]);
  const [inviteResourceId, setInviteResourceId] = useState<string>("");
  const [inviteExpiresInput, setInviteExpiresInput] = useState<string>("");

  const [revokeReason, setRevokeReason] = useState<string>(copy.revokeReasonDefault);
  const [directAcceptId, setDirectAcceptId] = useState<string>("");
  const [directAcceptVersion, setDirectAcceptVersion] = useState<string>("1");

  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<MutationFeedback | null>(null);
  const [inspectTarget, setInspectTarget] = useState<InspectTarget | null>(null);

  const requestSeqRef = useRef<number>(0);
  const prevLocaleRef = useRef<Locale>(effectiveLocale);
  const localeRef = useRef<Locale>(effectiveLocale);
  localeRef.current = effectiveLocale;

  useEffect(() => {
    const prevDefault = COPY[prevLocaleRef.current].revokeReasonDefault;
    if (prevLocaleRef.current !== effectiveLocale) {
      setRevokeReason((current) =>
        current.trim() === "" || current === prevDefault ? copy.revokeReasonDefault : current,
      );
      prevLocaleRef.current = effectiveLocale;
    }
  }, [effectiveLocale, copy.revokeReasonDefault]);

  const clearStepUpProof = useCallback(() => {
    setBoundStepUp(null);
    setStepUpKey((prev) => prev + 1);
  }, []);

  const loadTeam = useCallback(
    async (silent = false) => {
      const seq = requestSeqRef.current + 1;
      requestSeqRef.current = seq;

      if (silent) {
        setRefreshing(true);
      } else {
        setLoadPhase("LOADING");
        setLoadError(null);
      }

      try {
        const envelope = await listTeam(tenantId);
        if (requestSeqRef.current !== seq) {
          return;
        }
        setTeamData(envelope.result);
        setLoadError(null);
        setLoadPhase("READY");
      } catch (err: unknown) {
        if (requestSeqRef.current !== seq) {
          return;
        }
        const apiErr: ApiError = isApiError(err)
          ? err
          : {
              code: "UNKNOWN",
              correlation_id: null,
              retryable: false,
              httpStatus: 0,
              offline: false,
              unknown: true,
            };
        setLoadError(apiErr);
        const upperCode = apiErr.code.toUpperCase();
        if (
          !silent ||
          upperCode === "FORBIDDEN" ||
          upperCode === "UNAUTHENTICATED" ||
          apiErr.httpStatus === 401 ||
          apiErr.httpStatus === 403
        ) {
          setTeamData(null);
          setLoadPhase("ERROR");
        } else {
          const curLocale = localeRef.current;
          setFeedback(toMutationErrorFeedback(apiErr, curLocale, COPY[curLocale]));
        }
      } finally {
        if (requestSeqRef.current === seq) {
          setRefreshing(false);
        }
      }
    },
    [tenantId],
  );

  useEffect(() => {
    clearStepUpProof();
    setFeedback(null);
    setInspectTarget(null);
    void loadTeam(false);
  }, [tenantId, clearStepUpProof, loadTeam]);

  const revokeTargetOptions = useMemo<readonly RevokeTargetOption[]>(() => {
    if (!teamData) {
      return [];
    }
    const items: RevokeTargetOption[] = [];
    const seen = new Set<string>();
    for (const member of teamData.members) {
      if (member.grants.length > 0) {
        for (const grant of member.grants) {
          if (!seen.has(grant.grant_id)) {
            seen.add(grant.grant_id);
            items.push({
              id: grant.grant_id,
              kind: "CAPABILITY",
              label: `${copy.stepUpTargetGrantPrefix}: ${grant.grant_id} (${member.subject_id})`,
            });
          }
        }
      } else if (member.capability_grant_id && !seen.has(member.capability_grant_id)) {
        seen.add(member.capability_grant_id);
        items.push({
          id: member.capability_grant_id,
          kind: "CAPABILITY",
          label: `${copy.stepUpTargetGrantPrefix}: ${member.capability_grant_id} (${member.subject_id})`,
        });
      }
    }
    for (const inv of teamData.invitations) {
      if (inv.state.toUpperCase() === "PENDING" && !seen.has(inv.id)) {
        seen.add(inv.id);
        items.push({
          id: inv.id,
          kind: "INVITATION",
          label: `${copy.stepUpTargetInvPrefix}: ${inv.id} (${inv.recipient_subject_id})`,
        });
      }
    }
    return items;
  }, [teamData, copy.stepUpTargetGrantPrefix, copy.stepUpTargetInvPrefix]);

  useEffect(() => {
    if (revokeTargetOptions.length === 0) {
      if (stepUpTargetGrantId !== "") {
        setStepUpTargetGrantId("");
      }
      return;
    }
    const stillPresent = revokeTargetOptions.some((opt) => opt.id === stepUpTargetGrantId);
    if (!stillPresent) {
      setStepUpTargetGrantId(revokeTargetOptions[0].id);
    }
  }, [revokeTargetOptions, stepUpTargetGrantId]);

  useEffect(() => {
    setBoundStepUp((prev) => {
      if (!prev) {
        return null;
      }
      const expectedTarget =
        stepUpCommandId === "CR-12.capability.revoke.v1" && stepUpTargetGrantId
          ? stepUpTargetGrantId
          : null;
      if (prev.commandId === stepUpCommandId && prev.targetId === expectedTarget) {
        return prev;
      }
      return null;
    });
  }, [stepUpCommandId, stepUpTargetGrantId]);

  const effectiveStepUpTargetId =
    stepUpCommandId === "CR-12.capability.revoke.v1" && stepUpTargetGrantId
      ? stepUpTargetGrantId
      : undefined;

  const handleStepUpReady = useCallback(
    (payload: StepUpReadyPayload) => {
      setBoundStepUp({
        proof: payload,
        commandId: stepUpCommandId,
        targetId: effectiveStepUpTargetId ?? null,
      });
    },
    [stepUpCommandId, effectiveStepUpTargetId],
  );

  const isInviteProofReady =
    boundStepUp !== null && boundStepUp.commandId === "CR-12.capability.invite.v1";

  const isRevokeProofReadyFor = useCallback(
    (targetId: string | null | undefined): boolean =>
      Boolean(
        targetId &&
          boundStepUp &&
          boundStepUp.commandId === "CR-12.capability.revoke.v1" &&
          boundStepUp.targetId === targetId,
      ),
    [boundStepUp],
  );

  const refreshAuthoritySafely = useCallback(async () => {
    if (!onAuthorityRefresh) {
      return;
    }
    try {
      await onAuthorityRefresh();
    } catch {
      // Authority refresh errors are handled by the host shell; never mask mutation result.
    }
  }, [onAuthorityRefresh]);

  const availableCapSet = useMemo(() => {
    return new Set<string>(teamData?.available_capabilities ?? []);
  }, [teamData]);

  const selectableCapabilities = useMemo(() => {
    const merged: string[] = [...CANONICAL_CAPABILITIES];
    if (teamData) {
      for (const cap of teamData.available_capabilities) {
        if (!merged.includes(cap)) {
          merged.push(cap);
        }
      }
    }
    return merged;
  }, [teamData]);

  const invitationCounts = useMemo(() => {
    let pending = 0;
    let accepted = 0;
    let closed = 0;
    for (const inv of teamData?.invitations ?? []) {
      const st = inv.state.toUpperCase();
      if (st === "PENDING") {
        pending += 1;
      } else if (st === "ACCEPTED") {
        accepted += 1;
      } else {
        closed += 1;
      }
    }
    return { pending, accepted, closed };
  }, [teamData]);

  const toggleCapability = useCallback((cap: string) => {
    setSelectedCaps((prev) =>
      prev.includes(cap) ? prev.filter((item) => item !== cap) : [...prev, cap],
    );
  }, []);

  const effectiveRevokeReason =
    revokeReason.trim().length > 0 ? revokeReason.trim() : copy.revokeReasonDefault;

  const handleCreateInvitation = async (ev: FormEvent<HTMLFormElement>) => {
    ev.preventDefault();
    if (
      !boundStepUp ||
      boundStepUp.commandId !== "CR-12.capability.invite.v1" ||
      busyAction !== null
    ) {
      return;
    }
    const trimmedRecipient = recipientSelector.trim();
    if (!trimmedRecipient || selectedCaps.length === 0) {
      return;
    }

    const trimmedResource = inviteResourceId.trim();
    const trimmedExpires = inviteExpiresInput.trim();
    let parsedExpires: number | undefined;
    if (trimmedExpires.length > 0) {
      const num = Number.parseInt(trimmedExpires, 10);
      if (Number.isFinite(num) && num > 0) {
        parsedExpires = num;
      }
    }

    setBusyAction("invite");
    setFeedback(null);

    try {
      const envelope = await inviteCapability({
        tenant_id: tenantId,
        recipient_selector: trimmedRecipient,
        capabilities: selectedCaps,
        role_label: inviteRole,
        resource_id: trimmedResource.length > 0 ? trimmedResource : undefined,
        expires_in_secs: parsedExpires,
        proof_id: boundStepUp.proof.proofId,
      });

      clearStepUpProof();
      setSelectedCaps([]);
      setFeedback({
        kind: "SUCCESS",
        title: copy.inviteSuccessTitle,
        detail: copy.inviteSuccessDetail(
          envelope.result.id,
          envelope.result.recipient_subject_id,
        ),
        correlationId: envelope.correlation_id || null,
      });
      await loadTeam(true);
      await refreshAuthoritySafely();
    } catch (err: unknown) {
      if (
        isApiError(err) &&
        (err.code.toUpperCase() === "INVALID_STATE" ||
          err.code.toUpperCase() === "CHALLENGE_EXPIRED")
      ) {
        clearStepUpProof();
      }
      setFeedback(toMutationErrorFeedback(err, effectiveLocale, copy));
    } finally {
      setBusyAction(null);
    }
  };

  const handleAcceptInvitation = async (invitationId: string, expectedVersion: number) => {
    if (busyAction !== null) {
      return;
    }
    setBusyAction(`accept:${invitationId}`);
    setFeedback(null);

    try {
      const envelope = await acceptCapability({
        tenant_id: tenantId,
        invitation_id: invitationId,
        expected_version: Math.max(1, expectedVersion),
      });

      setFeedback({
        kind: "SUCCESS",
        title: copy.acceptSuccessTitle,
        detail: copy.acceptSuccessDetail(envelope.result.id),
        correlationId: envelope.correlation_id || null,
      });
      await refreshAuthoritySafely();
      await loadTeam(loadPhase === "READY");
    } catch (err: unknown) {
      setFeedback(toMutationErrorFeedback(err, effectiveLocale, copy));
    } finally {
      setBusyAction(null);
    }
  };

  const handleDirectAcceptSubmit = async (ev: FormEvent<HTMLFormElement>) => {
    ev.preventDefault();
    const trimmedId = directAcceptId.trim();
    if (!trimmedId || busyAction !== null) {
      return;
    }
    const parsedVer = Number.parseInt(directAcceptVersion.trim(), 10);
    const version = Number.isFinite(parsedVer) && parsedVer >= 1 ? parsedVer : 1;
    await handleAcceptInvitation(trimmedId, version);
  };

  const handleRevokeMemberGrant = async (
    member: TeamMemberItem,
    grant: TeamMemberGrantItem | null,
  ) => {
    const targetGrantId = grant?.grant_id ?? member.capability_grant_id ?? null;
    if (
      !boundStepUp ||
      boundStepUp.commandId !== "CR-12.capability.revoke.v1" ||
      !targetGrantId ||
      boundStepUp.targetId !== targetGrantId ||
      busyAction !== null
    ) {
      return;
    }
    setBusyAction(`revoke-grant:${targetGrantId}`);
    setFeedback(null);

    try {
      const envelope = await revokeCapability({
        tenant_id: tenantId,
        target_kind: "CAPABILITY",
        capability_grant_id: targetGrantId,
        member_subject_id: member.subject_id,
        reason: effectiveRevokeReason,
        expected_version: Math.max(1, grant ? grant.version : member.version),
        proof_id: boundStepUp.proof.proofId,
      });

      clearStepUpProof();
      setFeedback({
        kind: "SUCCESS",
        title: copy.revokeGrantSuccessTitle,
        detail: copy.revokeGrantSuccessDetail(envelope.result.id),
        correlationId: envelope.correlation_id || null,
      });
      await loadTeam(true);
      await refreshAuthoritySafely();
    } catch (err: unknown) {
      if (
        isApiError(err) &&
        (err.code.toUpperCase() === "INVALID_STATE" ||
          err.code.toUpperCase() === "CHALLENGE_EXPIRED")
      ) {
        clearStepUpProof();
      }
      setFeedback(toMutationErrorFeedback(err, effectiveLocale, copy));
    } finally {
      setBusyAction(null);
    }
  };

  const handleRevokeInvitation = async (inv: TeamInvitationItem) => {
    if (
      !boundStepUp ||
      boundStepUp.commandId !== "CR-12.capability.revoke.v1" ||
      boundStepUp.targetId !== inv.id ||
      busyAction !== null
    ) {
      return;
    }
    setBusyAction(`revoke-inv:${inv.id}`);
    setFeedback(null);

    try {
      const envelope = await revokeCapability({
        tenant_id: tenantId,
        target_kind: "INVITATION",
        invitation_id: inv.id,
        reason: effectiveRevokeReason,
        expected_version: Math.max(1, inv.version),
        proof_id: boundStepUp.proof.proofId,
      });

      clearStepUpProof();
      setFeedback({
        kind: "SUCCESS",
        title: copy.revokeInvSuccessTitle,
        detail: copy.revokeInvSuccessDetail(envelope.result.id),
        correlationId: envelope.correlation_id || null,
      });
      await loadTeam(true);
      await refreshAuthoritySafely();
    } catch (err: unknown) {
      if (
        isApiError(err) &&
        (err.code.toUpperCase() === "INVALID_STATE" ||
          err.code.toUpperCase() === "CHALLENGE_EXPIRED")
      ) {
        clearStepUpProof();
      }
      setFeedback(toMutationErrorFeedback(err, effectiveLocale, copy));
    } finally {
      setBusyAction(null);
    }
  };

  const handleBack = onBackHome ?? (onNavigate ? () => onNavigate("/") : undefined);
  const canDelegate = availableCapSet.has("capability.delegate");
  const isCompletelyEmpty =
    loadPhase === "READY" &&
    teamData !== null &&
    teamData.members.length === 0 &&
    teamData.invitations.length === 0;

  return (
    <section
      className="team-view stack-md"
      data-testid="team-view"
      aria-labelledby={headingId}
    >
      {/* Header & Context Bar */}
      <div className="card stack-sm">
        <div className="row-between">
          <div style={{ minWidth: 0 }}>
            <h1 id={headingId} style={{ margin: 0, fontSize: "1.25rem" }}>
              {copy.title}
            </h1>
            <p className="text-muted text-sm" style={{ margin: "4px 0 0" }}>
              {copy.subtitle}
            </p>
          </div>
          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="team-refresh-btn"
              disabled={loadPhase === "LOADING" || refreshing || busyAction !== null}
              onClick={() => void loadTeam(loadPhase === "READY")}
            >
              {refreshing ? copy.refreshingBtn : copy.refreshBtn}
            </button>
            {handleBack && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="team-back-btn"
                onClick={handleBack}
              >
                {copy.backBtn}
              </button>
            )}
          </div>
        </div>

        <div className="row-wrap">
          <span className="status-badge status-badge--neutral">
            {copy.tenantLabel}: <code>{tenantId}</code>
          </span>
          {communityId && (
            <span className="status-badge status-badge--neutral">
              {copy.communityLabel}: <code>{communityId}</code>
            </span>
          )}
          {boundStepUp ? (
            <StatusBadge
              tone="ok"
              label={copy.activeProofBadge}
              testId="team-stepup-active-badge"
            />
          ) : (
            <StatusBadge
              tone="neutral"
              label={copy.noActiveProofHint}
              testId="team-stepup-idle-badge"
            />
          )}
        </div>
      </div>

      {/* Explicit Authority & Separation Invariants */}
      <div className="card-subtle stack-xs" role="note" aria-label={copy.noticesHeading}>
        <p
          className="text-xs text-muted"
          style={{ margin: 0 }}
          data-testid="team-role-non-authority-notice"
        >
          • {copy.roleNonAuthorityNotice}
        </p>
        <p
          className="text-xs text-muted"
          style={{ margin: 0 }}
          data-testid="team-pending-zero-cap-notice"
        >
          • {copy.pendingZeroCapNotice}
        </p>
        <p
          className="text-xs text-muted"
          style={{ margin: 0 }}
          data-testid="team-binding-separation-notice"
        >
          • {copy.bindingSeparationNotice}
        </p>
      </div>

      {/* Mutation Feedback Banner */}
      {feedback?.kind === "SUCCESS" && (
        <div
          className="card state-panel state-panel--ok stack-xs"
          data-testid="team-mutation-success"
          role="status"
          aria-live="polite"
        >
          <p style={{ margin: 0, fontWeight: 700 }}>{feedback.title}</p>
          {feedback.detail && (
            <p className="text-sm" style={{ margin: 0 }}>
              {feedback.detail}
            </p>
          )}
          {feedback.correlationId && (
            <p className="mono-id" style={{ margin: 0 }}>
              {copy.correlationIdLabel}: {feedback.correlationId}
            </p>
          )}
        </div>
      )}

      {feedback?.kind === "ERROR" && (
        <ErrorState
          testId="team-mutation-error"
          code={feedback.code}
          message={feedback.title}
          detail={feedback.detail}
          correlationId={feedback.correlationId}
          retryable={false}
        />
      )}

      {feedback?.kind === "OFFLINE" && (
        <OfflineLimitedBanner
          testId="team-mutation-offline"
          onRetry={() => void loadTeam(loadPhase === "READY")}
        />
      )}

      {feedback?.kind === "UNKNOWN" && (
        <UnknownOutcomeBanner
          testId="team-mutation-unknown"
          correlationId={feedback.correlationId}
          onCheckState={() => void loadTeam(loadPhase === "READY")}
        />
      )}

      {/* Primary Load States */}
      {loadPhase === "LOADING" && (
        <LoadingState message={copy.loadingTeam} detail={copy.loadingDetail} />
      )}

      {loadPhase === "ERROR" && loadError && (
        <div className="stack-md">
          {loadError.offline ? (
            <OfflineLimitedBanner onRetry={() => void loadTeam(false)} />
          ) : loadError.unknown ? (
            <UnknownOutcomeBanner
              correlationId={loadError.correlation_id}
              onCheckState={() => void loadTeam(false)}
            />
          ) : (
            <ErrorState
              code={loadError.code}
              message={translateErrorCode(loadError.code, effectiveLocale)}
              detail={
                loadError.code.toUpperCase() === "FORBIDDEN"
                  ? `${copy.teamReadForbiddenHint} (${copy.serverCodeLabel}: ${loadError.code.toUpperCase()})`
                  : `${copy.serverCodeLabel}: ${loadError.code.toUpperCase()}`
              }
              correlationId={loadError.correlation_id}
              onRetry={() => void loadTeam(false)}
            />
          )}

          {loadError.code.toUpperCase() === "FORBIDDEN" && (
            <form
              className="card stack-sm"
              data-testid="team-direct-accept-panel"
              onSubmit={(ev) => void handleDirectAcceptSubmit(ev)}
              noValidate
            >
              <div>
                <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.directAcceptTitle}</h2>
                <p className="text-muted text-sm" style={{ margin: "4px 0 0" }}>
                  {copy.directAcceptDesc}
                </p>
              </div>
              <div>
                <label className="field-label" htmlFor={directAcceptFieldId}>
                  {copy.directAcceptIdLabel}
                </label>
                <input
                  id={directAcceptFieldId}
                  type="text"
                  className="field-input"
                  data-testid="team-direct-accept-id"
                  value={directAcceptId}
                  placeholder={copy.directAcceptIdPlaceholder}
                  onChange={(ev) => setDirectAcceptId(ev.target.value)}
                />
              </div>
              <div>
                <label className="field-label" htmlFor={directAcceptVerFieldId}>
                  {copy.directAcceptVersionLabel}
                </label>
                <input
                  id={directAcceptVerFieldId}
                  type="number"
                  min={1}
                  className="field-input"
                  data-testid="team-direct-accept-version"
                  value={directAcceptVersion}
                  onChange={(ev) => setDirectAcceptVersion(ev.target.value)}
                />
              </div>
              <div>
                <button
                  type="submit"
                  className="btn btn-primary touch-target"
                  data-testid="team-direct-accept-btn"
                  disabled={directAcceptId.trim().length === 0 || busyAction !== null}
                >
                  {busyAction?.startsWith("accept:") ? copy.acceptingBtn : copy.directAcceptBtn}
                </button>
              </div>
            </form>
          )}
        </div>
      )}

      {/* Ready Content */}
      {loadPhase === "READY" && teamData && (
        <>
          {isCompletelyEmpty && (
            <EmptyState
              testId="state-empty"
              title={copy.emptyWorkspaceTitle}
              message={copy.emptyWorkspaceBody}
            />
          )}

          {/* Section 1: Active Members & Grants */}
          <section className="card stack-sm" aria-labelledby="team-members-heading">
            <div className="row-between">
              <div style={{ minWidth: 0 }}>
                <h2 id="team-members-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
                  {copy.membersSectionTitle}
                </h2>
                <p className="text-muted text-sm" style={{ margin: "4px 0 0" }}>
                  {copy.membersSectionDesc}
                </p>
              </div>
              <StatusBadge
                tone="ok"
                label={`${teamData.members.length}`}
                testId="team-members-count"
              />
            </div>

            <div className="stack-sm" data-testid="team-members-list">
              {teamData.members.length === 0 ? (
                <EmptyState
                  testId="team-members-empty"
                  title={copy.membersEmptyTitle}
                  message={copy.membersEmptyBody}
                />
              ) : (
                teamData.members.map((member) => {
                  const primaryGrantKey = member.capability_grant_id ?? member.subject_id;
                  const roleDisplay = copy.roleNames[member.role_label] ?? member.role_label;
                  const primaryScope =
                    member.grants.length > 0
                      ? formatScopeLabel(member.grants[0].resource_id, copy)
                      : copy.scopeTenantWide;
                  const multiGrants = member.grants.length > 1;

                  return (
                    <article
                      key={member.subject_id}
                      className="card-subtle stack-sm"
                      data-testid={`team-member-card-${member.subject_id}`}
                    >
                      <div className="row-between">
                        <div className="stack-xs">
                          <span className="text-xs text-muted">{copy.memberSubjectLabel}</span>
                          <strong className="mono-id" style={{ fontSize: "0.875rem" }}>
                            {member.subject_id}
                          </strong>
                        </div>
                        <StatusBadge tone="ok" label={copy.memberStateActive} />
                      </div>

                      <dl className="status-dl">
                        <div className="status-dl-row">
                          <dt>{copy.roleLabelField}</dt>
                          <dd>
                            <span>{roleDisplay}</span>{" "}
                            <span className="text-xs text-muted">({copy.roleLabelOnlyTag})</span>
                          </dd>
                        </div>
                        <div className="status-dl-row">
                          <dt>{copy.scopeLabel}</dt>
                          <dd>{primaryScope}</dd>
                        </div>
                        <div className="status-dl-row">
                          <dt>{copy.versionLabel}</dt>
                          <dd>v{member.version}</dd>
                        </div>
                        {member.capability_grant_id && (
                          <div className="status-dl-row">
                            <dt>{copy.grantIdLabel}</dt>
                            <dd>
                              <code>{member.capability_grant_id}</code>
                            </dd>
                          </div>
                        )}
                      </dl>

                      <div className="stack-xs">
                        <span className="text-xs text-muted">{copy.capabilitiesLabel}</span>
                        {member.capabilities.length === 0 ? (
                          <span className="text-xs text-muted">{copy.noCapabilitiesText}</span>
                        ) : (
                          <div className="row-wrap">
                            {member.capabilities.map((cap) => (
                              <StatusBadge
                                key={cap}
                                tone="info"
                                icon="•"
                                label={cap}
                                testId={`team-member-cap-${member.subject_id}-${cap}`}
                              />
                            ))}
                          </div>
                        )}
                      </div>

                      <div className="row-wrap">
                        {multiGrants ? (
                          member.grants.map((grant) => {
                            const actionKey = `revoke-grant:${grant.grant_id}`;
                            const grantRevokeEnabled = isRevokeProofReadyFor(grant.grant_id);
                            return (
                              <button
                                key={grant.grant_id}
                                type="button"
                                className="btn btn-danger touch-target"
                                data-testid={`team-revoke-btn-${grant.grant_id}`}
                                disabled={!grantRevokeEnabled || busyAction !== null}
                                onClick={() => void handleRevokeMemberGrant(member, grant)}
                              >
                                {busyAction === actionKey
                                  ? copy.revokingBtn
                                  : `${copy.revokeGrantBtn} (${grant.grant_id})`}
                              </button>
                            );
                          })
                        ) : (
                          <button
                            type="button"
                            className="btn btn-danger touch-target"
                            data-testid={`team-revoke-btn-${primaryGrantKey}`}
                            disabled={
                              !isRevokeProofReadyFor(
                                member.grants[0]?.grant_id ?? member.capability_grant_id,
                              ) || busyAction !== null
                            }
                            onClick={() =>
                              void handleRevokeMemberGrant(member, member.grants[0] ?? null)
                            }
                          >
                            {busyAction === `revoke-grant:${primaryGrantKey}`
                              ? copy.revokingBtn
                              : copy.revokeGrantBtn}
                          </button>
                        )}
                        <button
                          type="button"
                          className="btn btn-secondary touch-target"
                          data-testid={`team-member-details-btn-${member.subject_id}`}
                          onClick={() => setInspectTarget({ kind: "MEMBER", member })}
                        >
                          {copy.detailsBtn}
                        </button>
                      </div>

                      {!(multiGrants
                        ? member.grants.some((g) => isRevokeProofReadyFor(g.grant_id))
                        : isRevokeProofReadyFor(
                            member.grants[0]?.grant_id ?? member.capability_grant_id,
                          )) && (
                        <p className="text-xs text-muted" style={{ margin: 0 }}>
                          {copy.revokeNeedsStepUpHint}
                        </p>
                      )}
                    </article>
                  );
                })
              )}
            </div>
          </section>

          {/* Section 2: Pending vs Accepted Invitations */}
          <section className="card stack-sm" aria-labelledby="team-invitations-heading">
            <div className="row-between">
              <div style={{ minWidth: 0 }}>
                <h2 id="team-invitations-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
                  {copy.invitationsSectionTitle}
                </h2>
                <p className="text-muted text-sm" style={{ margin: "4px 0 0" }}>
                  {copy.invitationsSectionDesc}
                </p>
              </div>
              <div className="row-wrap">
                <StatusBadge
                  tone="warn"
                  label={`${copy.pendingCountLabel}: ${invitationCounts.pending}`}
                  testId="team-invitations-pending-count"
                />
                <StatusBadge
                  tone="ok"
                  label={`${copy.acceptedCountLabel}: ${invitationCounts.accepted}`}
                  testId="team-invitations-accepted-count"
                />
                {invitationCounts.closed > 0 && (
                  <StatusBadge
                    tone="neutral"
                    label={`${copy.closedCountLabel}: ${invitationCounts.closed}`}
                  />
                )}
              </div>
            </div>

            <div className="stack-sm" data-testid="team-invitations-list">
              {teamData.invitations.length === 0 ? (
                <EmptyState
                  testId="team-invitations-empty"
                  title={copy.invitationsEmptyTitle}
                  message={copy.invitationsEmptyBody}
                />
              ) : (
                teamData.invitations.map((inv) => {
                  const badge = invitationBadgeMeta(inv.state, copy);
                  const isPending = inv.state.toUpperCase() === "PENDING";
                  const isMatchingRecipient =
                    !currentSubjectId || currentSubjectId === inv.recipient_subject_id;
                  const canShowRevoke =
                    !currentSubjectId ||
                    currentSubjectId === inv.inviter_subject_id ||
                    canDelegate;
                  const roleDisplay = copy.roleNames[inv.role_label] ?? inv.role_label;

                  return (
                    <article
                      key={inv.id}
                      className="card-subtle stack-sm"
                      data-testid={`team-invitation-card-${inv.id}`}
                    >
                      <div className="row-between">
                        <div className="stack-xs">
                          <span className="text-xs text-muted">{copy.invitationIdLabel}</span>
                          <strong className="mono-id" style={{ fontSize: "0.875rem" }}>
                            {inv.id}
                          </strong>
                        </div>
                        <StatusBadge
                          tone={badge.tone}
                          icon={badge.icon}
                          label={badge.label}
                          testId={`team-invitation-status-${inv.id}`}
                        />
                      </div>

                      {isPending && (
                        <p
                          className="text-xs"
                          style={{ margin: 0, fontWeight: 600 }}
                          data-testid={`team-invitation-zero-cap-${inv.id}`}
                        >
                          ! {copy.pendingZeroCapBadgeDetail}
                        </p>
                      )}

                      <dl className="status-dl">
                        <div className="status-dl-row">
                          <dt>{copy.recipientLabel}</dt>
                          <dd>
                            <code>{inv.recipient_subject_id}</code>
                          </dd>
                        </div>
                        <div className="status-dl-row">
                          <dt>{copy.inviterLabel}</dt>
                          <dd>
                            <code>{inv.inviter_subject_id}</code>
                          </dd>
                        </div>
                        <div className="status-dl-row">
                          <dt>{copy.roleLabelField}</dt>
                          <dd>
                            <span>{roleDisplay}</span>{" "}
                            <span className="text-xs text-muted">({copy.roleLabelOnlyTag})</span>
                          </dd>
                        </div>
                        <div className="status-dl-row">
                          <dt>{copy.scopeLabel}</dt>
                          <dd>{formatScopeLabel(inv.resource_id, copy)}</dd>
                        </div>
                        <div className="status-dl-row">
                          <dt>{copy.versionLabel}</dt>
                          <dd>v{inv.version}</dd>
                        </div>
                        <div className="status-dl-row">
                          <dt>{copy.expiresAtLabel}</dt>
                          <dd>{formatUtcDateTime(inv.expires_at, effectiveLocale)}</dd>
                        </div>
                      </dl>

                      <div className="stack-xs">
                        <span className="text-xs text-muted">{copy.requestedCapsLabel}</span>
                        <div className="row-wrap">
                          {inv.capabilities.map((cap) => (
                            <StatusBadge
                              key={cap}
                              tone={isPending ? "warn" : "neutral"}
                              icon="•"
                              label={cap}
                            />
                          ))}
                        </div>
                      </div>

                      <div className="row-wrap">
                        {isPending && isMatchingRecipient && (
                          <button
                            type="button"
                            className="btn btn-primary touch-target"
                            data-testid={`team-accept-btn-${inv.id}`}
                            disabled={busyAction !== null}
                            onClick={() => void handleAcceptInvitation(inv.id, inv.version)}
                          >
                            {busyAction === `accept:${inv.id}`
                              ? copy.acceptingBtn
                              : copy.acceptInvitationBtn}
                          </button>
                        )}
                        {isPending && canShowRevoke && (
                          <button
                            type="button"
                            className="btn btn-danger touch-target"
                            data-testid={`team-revoke-inv-btn-${inv.id}`}
                            disabled={!isRevokeProofReadyFor(inv.id) || busyAction !== null}
                            onClick={() => void handleRevokeInvitation(inv)}
                          >
                            {busyAction === `revoke-inv:${inv.id}`
                              ? copy.revokingBtn
                              : copy.revokeInvitationBtn}
                          </button>
                        )}
                        <button
                          type="button"
                          className="btn btn-secondary touch-target"
                          data-testid={`team-invitation-details-btn-${inv.id}`}
                          onClick={() => setInspectTarget({ kind: "INVITATION", invitation: inv })}
                        >
                          {copy.detailsBtn}
                        </button>
                      </div>

                      {isPending && !isMatchingRecipient && (
                        <p className="text-xs text-muted" style={{ margin: 0 }}>
                          {copy.acceptRecipientOnlyNote}: <code>{inv.recipient_subject_id}</code>
                        </p>
                      )}
                    </article>
                  );
                })
              )}
            </div>
          </section>

          {/* Section 3: Step-Up Proof & Revocation Reason */}
          <section className="card stack-sm" aria-labelledby="team-stepup-heading">
            <div>
              <h2 id="team-stepup-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
                {copy.stepUpSectionTitle}
              </h2>
              <p className="text-muted text-sm" style={{ margin: "4px 0 0" }}>
                {copy.stepUpSectionDesc}
              </p>
            </div>

            <div className="stack-xs">
              <div>
                <label className="field-label" htmlFor={stepUpActionFieldId}>
                  {copy.stepUpActionLabel}
                </label>
                <select
                  id={stepUpActionFieldId}
                  className="field-select"
                  data-testid="team-stepup-action-select"
                  value={stepUpCommandId}
                  disabled={busyAction !== null}
                  onChange={(ev) => setStepUpCommandId(ev.target.value as StepUpCommandId)}
                >
                  <option value="CR-12.capability.invite.v1">
                    {copy.stepUpActionInviteOption}
                  </option>
                  <option value="CR-12.capability.revoke.v1">
                    {copy.stepUpActionRevokeOption}
                  </option>
                </select>
              </div>

              {stepUpCommandId === "CR-12.capability.revoke.v1" && (
                <div>
                  <label className="field-label" htmlFor={stepUpTargetFieldId}>
                    {copy.stepUpTargetLabel}
                  </label>
                  <select
                    id={stepUpTargetFieldId}
                    className="field-select"
                    data-testid="team-stepup-target-select"
                    value={stepUpTargetGrantId}
                    disabled={busyAction !== null || revokeTargetOptions.length === 0}
                    onChange={(ev) => setStepUpTargetGrantId(ev.target.value)}
                  >
                    {revokeTargetOptions.length === 0 ? (
                      <option value="">{copy.stepUpTargetEmptyOption}</option>
                    ) : (
                      revokeTargetOptions.map((opt) => (
                        <option key={opt.id} value={opt.id}>
                          {opt.label}
                        </option>
                      ))
                    )}
                  </select>
                </div>
              )}
            </div>

            <StepUpPanel
              key={stepUpKey}
              scope={{ kind: "TENANT", tenant_id: tenantId }}
              intentCommandId={stepUpCommandId}
              intentTargetId={effectiveStepUpTargetId}
              testIdPrefix="team-stepup"
              disabled={
                busyAction !== null ||
                (stepUpCommandId === "CR-12.capability.revoke.v1" && !stepUpTargetGrantId)
              }
              onReady={handleStepUpReady}
            />

            {boundStepUp && (
              <div className="card-subtle stack-xs" data-testid="team-active-proof-summary">
                <span className="text-xs text-muted">
                  {copy.stepUpBoundCommandLabel}: <code>{boundStepUp.commandId}</code>
                </span>
                {boundStepUp.targetId && (
                  <span className="text-xs text-muted">
                    {copy.stepUpBoundTargetLabel}: <code>{boundStepUp.targetId}</code>
                  </span>
                )}
                <span className="text-xs text-muted">
                  {copy.activeProofExpires}:{" "}
                  {formatUtcDateTime(boundStepUp.proof.expiresAt, effectiveLocale)}
                </span>
                <span className="mono-id">proof_id: {boundStepUp.proof.proofId}</span>
              </div>
            )}

            <div>
              <label className="field-label" htmlFor={revokeReasonFieldId}>
                {copy.revokeReasonLabel}
              </label>
              <input
                id={revokeReasonFieldId}
                type="text"
                className="field-input"
                data-testid="team-revoke-reason"
                value={revokeReason}
                onChange={(ev) => setRevokeReason(ev.target.value)}
              />
              <p className="text-xs text-muted" style={{ margin: "4px 0 0" }}>
                {copy.revokeReasonHint}
              </p>
            </div>
          </section>

          {/* Section 4: Create Invitation Form (Delegation Subset + Step-Up Gated) */}
          <form
            className="card stack-sm"
            data-testid="team-invite-form"
            aria-labelledby="team-invite-heading"
            onSubmit={(ev) => void handleCreateInvitation(ev)}
            noValidate
          >
            <div>
              <h2 id="team-invite-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
                {copy.createInviteTitle}
              </h2>
              <p className="text-muted text-sm" style={{ margin: "4px 0 0" }}>
                {copy.createInviteDesc}
              </p>
            </div>

            <div>
              <label className="field-label" htmlFor={recipientFieldId}>
                {copy.recipientInputLabel}
              </label>
              <input
                id={recipientFieldId}
                type="text"
                className="field-input"
                data-testid="team-invite-recipient"
                value={recipientSelector}
                placeholder={copy.recipientPlaceholder}
                disabled={busyAction !== null}
                onChange={(ev) => setRecipientSelector(ev.target.value)}
              />
              <div className="row-wrap" style={{ marginTop: "6px" }}>
                <span className="text-xs text-muted">{copy.recipientPresetsLabel}:</span>
                {RECIPIENT_PRESETS.map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    className="btn btn-secondary touch-target"
                    style={{ padding: "6px 10px", fontSize: "0.75rem" }}
                    disabled={busyAction !== null}
                    onClick={() => setRecipientSelector(preset)}
                  >
                    {preset}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <label className="field-label" htmlFor={roleFieldId}>
                {copy.roleSelectLabel}
              </label>
              <select
                id={roleFieldId}
                className="field-select"
                data-testid="team-invite-role"
                value={inviteRole}
                disabled={busyAction !== null}
                onChange={(ev) => setInviteRole(ev.target.value as InviteRoleOption)}
              >
                {ROLE_OPTIONS.map((roleOpt) => (
                  <option key={roleOpt} value={roleOpt}>
                    {copy.roleNames[roleOpt] ?? roleOpt}
                  </option>
                ))}
              </select>
              <p className="text-xs text-muted" style={{ margin: "4px 0 0" }}>
                {copy.roleSelectHint}
              </p>
            </div>

            <fieldset
              className="card-subtle stack-xs"
              style={{ margin: 0 }}
            >
              <legend className="text-sm" style={{ fontWeight: 700, padding: "0 4px" }}>
                {copy.capabilitiesSelectLabel}
              </legend>
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.capabilitiesSelectHint}
              </p>

              <div className="stack-xs" style={{ marginTop: "4px" }}>
                {selectableCapabilities.map((cap) => {
                  const checked = selectedCaps.includes(cap);
                  const held = availableCapSet.has(cap);
                  const description = copy.capDescriptions[cap];

                  return (
                    <label
                      key={cap}
                      style={{
                        display: "flex",
                        alignItems: "flex-start",
                        gap: "10px",
                        minHeight: "44px",
                        padding: "8px 10px",
                        borderRadius: "8px",
                        border: "1px solid var(--border-hairline, #E2E8F0)",
                        backgroundColor: "var(--bg-surface, #FFFFFF)",
                        cursor: busyAction !== null ? "not-allowed" : "pointer",
                      }}
                    >
                      <input
                        type="checkbox"
                        data-testid={`team-invite-cap-${cap}`}
                        checked={checked}
                        disabled={busyAction !== null}
                        onChange={() => toggleCapability(cap)}
                        style={{
                          width: "20px",
                          height: "20px",
                          marginTop: "2px",
                          flexShrink: 0,
                        }}
                      />
                      <span className="stack-xs" style={{ flex: "1 1 auto" }}>
                        <span className="row-wrap">
                          <code>{cap}</code>
                          <StatusBadge
                            tone={held ? "ok" : "warn"}
                            icon={held ? "✓" : "!"}
                            label={held ? copy.capHeldTag : copy.capOutsideGrantTag}
                          />
                        </span>
                        {description && (
                          <span className="text-xs text-muted">{description}</span>
                        )}
                      </span>
                    </label>
                  );
                })}
              </div>
            </fieldset>

            <div>
              <label className="field-label" htmlFor={resourceFieldId}>
                {copy.resourceInputLabel}
              </label>
              <input
                id={resourceFieldId}
                type="text"
                className="field-input"
                data-testid="team-invite-resource"
                value={inviteResourceId}
                placeholder={copy.resourcePlaceholder}
                disabled={busyAction !== null}
                onChange={(ev) => setInviteResourceId(ev.target.value)}
              />
            </div>

            <div>
              <label className="field-label" htmlFor={expiresFieldId}>
                {copy.expiresInputLabel}
              </label>
              <input
                id={expiresFieldId}
                type="number"
                min={60}
                max={604800}
                className="field-input"
                data-testid="team-invite-expires"
                value={inviteExpiresInput}
                placeholder={copy.expiresPlaceholder}
                disabled={busyAction !== null}
                onChange={(ev) => setInviteExpiresInput(ev.target.value)}
              />
            </div>

            {selectedCaps.length === 0 && (
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.selectCapRequiredHint}
              </p>
            )}

            <div className="row-wrap">
              <button
                type="submit"
                className="btn btn-primary touch-target"
                data-testid="team-invite-submit-btn"
                disabled={
                  !isInviteProofReady ||
                  recipientSelector.trim().length === 0 ||
                  selectedCaps.length === 0 ||
                  busyAction !== null
                }
              >
                {busyAction === "invite" ? copy.submittingInviteBtn : copy.submitInviteBtn}
              </button>
            </div>
          </form>
        </>
      )}

      {/* Accessible SafeDialog for inspecting member grants or invitation metadata */}
      <SafeDialog
        open={inspectTarget !== null}
        title={
          inspectTarget?.kind === "MEMBER"
            ? copy.dialogMemberTitle
            : copy.dialogInvitationTitle
        }
        onClose={() => setInspectTarget(null)}
        closeLabel={copy.dialogCloseBtn}
        testId="team-details-dialog"
        footer={
          <button
            type="button"
            className="btn btn-secondary touch-target"
            onClick={() => setInspectTarget(null)}
          >
            {copy.dialogCloseBtn}
          </button>
        }
      >
        {inspectTarget?.kind === "MEMBER" && (
          <div className="stack-sm">
            <p className="mono-id" style={{ margin: 0 }}>
              {copy.memberSubjectLabel}: {inspectTarget.member.subject_id}
            </p>
            <p className="text-sm" style={{ margin: 0 }}>
              {copy.roleLabelField}:{" "}
              {copy.roleNames[inspectTarget.member.role_label] ?? inspectTarget.member.role_label}{" "}
              ({copy.roleLabelOnlyTag})
            </p>
            <h3 style={{ margin: "4px 0 0", fontSize: "0.95rem" }}>
              {copy.dialogGrantsHeading}
            </h3>
            {inspectTarget.member.grants.length === 0 ? (
              <p className="text-sm text-muted" style={{ margin: 0 }}>
                {copy.dialogNoGrants}
              </p>
            ) : (
              inspectTarget.member.grants.map((g) => (
                <div key={g.grant_id} className="card-subtle stack-xs">
                  <span className="mono-id">
                    {copy.grantIdLabel}: {g.grant_id} (v{g.version})
                  </span>
                  <span className="text-xs text-muted">
                    {copy.scopeLabel}: {formatScopeLabel(g.resource_id, copy)}
                  </span>
                  <span className="text-xs text-muted">
                    {g.delegable ? copy.delegableYes : copy.delegableNo}
                  </span>
                </div>
              ))
            )}
          </div>
        )}

        {inspectTarget?.kind === "INVITATION" && (
          <div className="stack-sm">
            <p className="mono-id" style={{ margin: 0 }}>
              {copy.invitationIdLabel}: {inspectTarget.invitation.id} (v
              {inspectTarget.invitation.version})
            </p>
            <p className="text-sm" style={{ margin: 0 }}>
              {copy.recipientLabel}: <code>{inspectTarget.invitation.recipient_subject_id}</code> (
              {inspectTarget.invitation.recipient_selector})
            </p>
            <p className="text-sm" style={{ margin: 0 }}>
              {copy.inviterLabel}: <code>{inspectTarget.invitation.inviter_subject_id}</code>
            </p>
            <p className="text-sm" style={{ margin: 0 }}>
              {copy.scopeLabel}: {formatScopeLabel(inspectTarget.invitation.resource_id, copy)}
            </p>
            <p className="text-sm" style={{ margin: 0 }}>
              {copy.expiresAtLabel}:{" "}
              {formatUtcDateTime(inspectTarget.invitation.expires_at, effectiveLocale)}
            </p>
          </div>
        )}
      </SafeDialog>
    </section>
  );
}

export default TeamView;
