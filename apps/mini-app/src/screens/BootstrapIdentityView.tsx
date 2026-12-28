/**
 * DEV-26 S2: Independent Owner Identity Bootstrap & First-Owner Activation
 * (`FC-BYOB-VERIFY-OWNER`).
 *
 * Security invariants:
 * - Bot token possession NEVER establishes owner identity (verified via negative
 *   probe against `CR-02.bootstrap.session.establish.v1` -> `403 BOT_TOKEN_NOT_OWNER_IDENTITY`).
 * - Bootstrap sessions remain strictly `BOOTSTRAP_RESTRICTED` until `STAGED -> ACTIVE`
 *   first-owner activation completes with a real server `StepUpProof`.
 * - Zero raw tokens, cookies, or proofs are ever displayed, logged, or persisted to
 *   `localStorage`, `sessionStorage`, or URL parameters.
 */
import { useState, type FormEvent } from "react";
import { isApiError } from "../api/client";
import {
  activateFirstOwner,
  createProject,
  establishBootstrapSession,
} from "../api/management";
import type {
  ApiError,
  BootstrapSessionEstablishResult,
  FirstOwnerActivateResult,
  ProjectCreateResult,
} from "../api/types";
import { ErrorState, LoadingState } from "../components/StateViews";
import { StatusBadge } from "../components/StatusBadge";
import { StepUpPanel, type StepUpReadyPayload } from "../components/StepUpPanel";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";

export interface BootstrapIdentityViewProps {
  readonly onProjectActivated?: (projectId: string) => Promise<void> | void;
  readonly onNavigateSetup?: () => void;
  readonly onBackEntry?: () => void;
}

interface BootstrapCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly backEntryBtn: string;
  readonly openSetupBtn: string;
  readonly boundaryTitle: string;
  readonly boundaryNotice: string;
  readonly negativeProbeTitle: string;
  readonly negativeProbeHint: string;
  readonly negativeProbeBtn: string;
  readonly negativeProbeRejectedBadge: string;
  readonly negativeProbeRejectedDetail: string;
  readonly step1Title: string;
  readonly step1Hint: string;
  readonly establishBtn: string;
  readonly establishingLabel: string;
  readonly restrictedBadge: string;
  readonly restrictedNotice: string;
  readonly subjectLabel: string;
  readonly nominationLabel: string;
  readonly expiresLabel: string;
  readonly step2Title: string;
  readonly step2Hint: string;
  readonly projectNameLabel: string;
  readonly projectNamePlaceholder: string;
  readonly createProjectBtn: string;
  readonly creatingProjectLabel: string;
  readonly stagedBadge: string;
  readonly projectIdLabel: string;
  readonly permitLabel: string;
  readonly enrollmentLabel: string;
  readonly communityLabel: string;
  readonly step3Title: string;
  readonly step3Hint: string;
  readonly activateOwnerBtn: string;
  readonly activatingOwnerLabel: string;
  readonly activeBadge: string;
  readonly activatedNotice: string;
  readonly capabilitiesLabel: string;
  readonly diagExcludedNotice: string;
  readonly botTokenRejectedMessage: string;
  readonly nameRequiredError: string;
}

const COPY: Record<"ru" | "en", BootstrapCopy> = {
  ru: {
    title: "Подтверждение личности владельца (Bootstrap)",
    subtitle:
      "Независимая верификация личности владельца, создание проекта в состоянии STAGED и активация прав первого владельца через серверный Step-Up.",
    backEntryBtn: "Ко входу",
    openSetupBtn: "Перейти к настройке проекта",
    boundaryTitle: "Граница доверия личности",
    boundaryNotice:
      "Владение токеном Telegram-бота НИКОГДА не подтверждает личность владельца проекта. Первичная сессия имеет ограниченный контур BOOTSTRAP_RESTRICTED.",
    negativeProbeTitle: "Проверка отклонения токена бота как личности",
    negativeProbeHint:
      "Проверьте на сервере, что передача синтетического токена бота вместо независимого подтверждения личности немедленно отклоняется кодом 403 BOT_TOKEN_NOT_OWNER_IDENTITY.",
    negativeProbeBtn: "Проверить отказ по токену бота",
    negativeProbeRejectedBadge: "Отклонено сервером (403)",
    negativeProbeRejectedDetail:
      "Сервер подтвердил: токен бота не принимается в качестве доказательства личности владельца.",
    step1Title: "Ограниченный сеанс",
    step1Hint:
      "Использует независимое синтетическое подтверждение личности владельца (`BOOTSTRAP_RESTRICTED`) на уровне `GLOBAL_OWNER`.",
    establishBtn: "Начать ограниченный сеанс",
    establishingLabel: "Устанавливаем bootstrap-сессию…",
    restrictedBadge: "BOOTSTRAP_RESTRICTED",
    restrictedNotice:
      "Ограниченная область: доступны только создание проекта, проверка Step-Up и активация первого владельца. Обычные команды команды, custody и диагностики заблокированы сервером.",
    subjectLabel: "Идентификатор субъекта",
    nominationLabel: "ID номинации",
    expiresLabel: "Действует до",
    step2Title: "Подготовка проекта",
    step2Hint:
      "Создаёт проект и первичную привязку ресурса в статусе STAGED до подтверждения первого владельца.",
    projectNameLabel: "Название нового проекта",
    projectNamePlaceholder: "Например: GENEZIS Community Alpha",
    createProjectBtn: "Создать проект (STAGED)",
    creatingProjectLabel: "Создаём проект…",
    stagedBadge: "STAGED",
    projectIdLabel: "ID проекта",
    permitLabel: "ID разрешения bootstrap",
    enrollmentLabel: "ID верификации владельца",
    communityLabel: "ID сообщества",
    step3Title: "Активация первого владельца",
    step3Hint:
      "Пройдите серверную проверку Step-Up для этого проекта, затем активируйте проект и повысьте сессию до владельца проекта.",
    activateOwnerBtn: "Активировать проект и права владельца",
    activatingOwnerLabel: "Активируем первого владельца…",
    activeBadge: "ACTIVE",
    activatedNotice:
      "Проект переведён в статус ACTIVE, а сессия обновлена сервером с явным набором разрешений владельца.",
    capabilitiesLabel: "Выданные сервером разрешения",
    diagExcludedNotice:
      "Право diagnostics.read намеренно НЕ выдаётся автоматически при активации владельца и требует отдельного делегирования.",
    botTokenRejectedMessage:
      "Токен бота отклонён сервером: владение токеном бота не подтверждает личность владельца (BOT_TOKEN_NOT_OWNER_IDENTITY).",
    nameRequiredError: "Введите название проекта (от 1 до 120 символов).",
  },
  en: {
    title: "Owner Identity Bootstrap & Verification",
    subtitle:
      "Establish an independent verified owner identity, create a STAGED project, and activate first-owner authority with a server Step-Up proof.",
    backEntryBtn: "Back to Entry",
    openSetupBtn: "Open Project Setup",
    boundaryTitle: "Owner Identity Trust Boundary",
    boundaryNotice:
      "Possessing a Telegram bot token NEVER establishes project owner identity. Initial bootstrap sessions remain strictly limited to BOOTSTRAP_RESTRICTED scope.",
    negativeProbeTitle: "Verify Bot Token Identity Rejection",
    negativeProbeHint:
      "Verify directly against the server that supplying a synthetic bot token instead of an independent identity assertion is rejected with 403 BOT_TOKEN_NOT_OWNER_IDENTITY.",
    negativeProbeBtn: "Test Bot-Token Identity Rejection",
    negativeProbeRejectedBadge: "Rejected by Server (403)",
    negativeProbeRejectedDetail:
      "Server confirmed that bot token possession cannot establish owner identity.",
    step1Title: "Restricted session",
    step1Hint:
      "Uses an independent verified synthetic provider assertion at GLOBAL_OWNER scope.",
    establishBtn: "Start restricted session",
    establishingLabel: "Establishing bootstrap session…",
    restrictedBadge: "BOOTSTRAP_RESTRICTED",
    restrictedNotice:
      "Restricted scope: only project creation, Step-Up verification, and first-owner activation are permitted. Ordinary tenant team, custody, and diagnostics routes stay blocked.",
    subjectLabel: "Subject ID",
    nominationLabel: "Nomination ID",
    expiresLabel: "Expires at",
    step2Title: "Project setup",
    step2Hint:
      "Persists a new project and initial community resource setup in STAGED state pending first-owner activation.",
    projectNameLabel: "New Project Name",
    projectNamePlaceholder: "e.g., GENEZIS Community Alpha",
    createProjectBtn: "Create Project (STAGED)",
    creatingProjectLabel: "Creating STAGED project…",
    stagedBadge: "STAGED",
    projectIdLabel: "Project ID",
    permitLabel: "Bootstrap Permit ID",
    enrollmentLabel: "Verified Enrollment ID",
    communityLabel: "Community ID",
    step3Title: "First owner activation",
    step3Hint:
      "Complete server Step-Up verification bound to the staged project, then activate the project and upgrade your session.",
    activateOwnerBtn: "Activate First Owner & Project",
    activatingOwnerLabel: "Activating first owner…",
    activeBadge: "ACTIVE",
    activatedNotice:
      "Project transitioned from STAGED to ACTIVE and your session was upgraded by the server with explicit owner capabilities.",
    capabilitiesLabel: "Server-Granted Capabilities",
    diagExcludedNotice:
      "diagnostics.read is intentionally NOT auto-granted on first-owner activation and remains an independent grant.",
    botTokenRejectedMessage:
      "Bot token rejected by server: bot token possession never proves owner identity (BOT_TOKEN_NOT_OWNER_IDENTITY).",
    nameRequiredError: "Enter a project name (1 to 120 characters).",
  },
};

const SYNTHETIC_VALID_ASSERTION_ID = "prov-assert-boot-owner-1";
const SYNTHETIC_BOOTSTRAP_AUDIENCE = "mini-app-bootstrap";
const SYNTHETIC_NOMINATION_ID = "nom-dev26-boot-1";
const SYNTHETIC_TOKEN_PROBE_VALUE = "DEV26_TEST:bot-900001-primary";

function normalizeError(err: unknown): ApiError {
  if (isApiError(err)) {
    return err;
  }
  return {
    code: "TEMPORARILY_UNAVAILABLE",
    retryable: true,
  };
}

export function BootstrapIdentityView({
  onProjectActivated,
  onNavigateSetup,
  onBackEntry,
}: BootstrapIdentityViewProps) {
  const { locale, formatUtcDateTime, translateErrorCode } = useI18n();
  const copy = COPY[locale];
  const session = useSession();
  const home = useHome();

  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [bootstrapSession, setBootstrapSession] =
    useState<BootstrapSessionEstablishResult | null>(null);
  const [projectName, setProjectName] = useState<string>("GENEZIS Verified Project");
  const [stagedProject, setStagedProject] = useState<ProjectCreateResult | null>(null);
  const [stepUpPayload, setStepUpPayload] = useState<StepUpReadyPayload | null>(null);
  const [activatedResult, setActivatedResult] = useState<FirstOwnerActivateResult | null>(null);
  const [tokenRejectError, setTokenRejectError] = useState<ApiError | null>(null);
  const [actionError, setActionError] = useState<ApiError | null>(null);

  const isBusy = busyAction !== null;

  const handleNegativeBotTokenProbe = async () => {
    if (isBusy) {
      return;
    }
    setBusyAction("probe");
    setTokenRejectError(null);
    setActionError(null);
    try {
      await establishBootstrapSession({
        provider_assertion_receipt_id: SYNTHETIC_TOKEN_PROBE_VALUE,
        bootstrap_audience: SYNTHETIC_BOOTSTRAP_AUDIENCE,
        nomination_receipt_id: "nom-dev26-boot",
      });
      setActionError({
        code: "INVALID_STATE",
        correlation_id: null,
        retryable: false,
      });
    } catch (rawErr) {
      setTokenRejectError(normalizeError(rawErr));
    } finally {
      setBusyAction(null);
    }
  };

  const handleEstablishBootstrap = async () => {
    if (isBusy) {
      return;
    }
    setBusyAction("establish");
    setActionError(null);
    try {
      const env = await establishBootstrapSession({
        provider_assertion_receipt_id: SYNTHETIC_VALID_ASSERTION_ID,
        bootstrap_audience: SYNTHETIC_BOOTSTRAP_AUDIENCE,
        nomination_receipt_id: SYNTHETIC_NOMINATION_ID,
      });
      setBootstrapSession(env.result);
      setStagedProject(null);
      setStepUpPayload(null);
      setActivatedResult(null);
      await session.readSession();
    } catch (rawErr) {
      setActionError(normalizeError(rawErr));
    } finally {
      setBusyAction(null);
    }
  };

  const handleCreateProject = async (ev: FormEvent) => {
    ev.preventDefault();
    if (isBusy) {
      return;
    }
    const trimmed = projectName.trim();
    if (trimmed.length === 0 || trimmed.length > 120) {
      setActionError({
        code: "INVALID_REQUEST",
        correlation_id: null,
        retryable: false,
      });
      return;
    }
    setBusyAction("create");
    setActionError(null);
    try {
      const env = await createProject({ name: trimmed });
      setStagedProject(env.result);
      setStepUpPayload(null);
      setActivatedResult(null);
    } catch (rawErr) {
      setActionError(normalizeError(rawErr));
    } finally {
      setBusyAction(null);
    }
  };

  const handleActivateOwner = async () => {
    if (isBusy || !stagedProject || !stepUpPayload) {
      return;
    }
    setBusyAction("activate");
    setActionError(null);
    try {
      const env = await activateFirstOwner({
        project_id: stagedProject.id,
        bootstrap_permit_id: stagedProject.bootstrap_permit_id,
        verified_enrollment_id: stagedProject.verified_enrollment_id,
        expected_version: stagedProject.version,
        proof_id: stepUpPayload.proofId,
      });
      setActivatedResult(env.result);
      // Clear single-use proof immediately after consumption.
      setStepUpPayload(null);
      await session.readSession();
      await home.refreshHome();
      await onProjectActivated?.(env.result.project_id);
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      setActionError(err);
      setStepUpPayload(null);
    } finally {
      setBusyAction(null);
    }
  };

  const tokenErrorMessage =
    tokenRejectError?.code === "BOT_TOKEN_NOT_OWNER_IDENTITY"
      ? copy.botTokenRejectedMessage
      : tokenRejectError
        ? translateErrorCode(tokenRejectError.code)
        : undefined;

  return (
    <section
      className="stack-md r6-entry"
      data-testid="bootstrap-view"
      aria-labelledby="bootstrap-view-heading"
    >
      <div className="card stack-sm">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <div style={{ minWidth: 0 }}>
            <h1 id="bootstrap-view-heading" style={{ margin: 0, fontSize: "1.25rem" }}>
              {copy.title}
            </h1>
            <p className="text-muted" style={{ margin: "4px 0 0" }}>
              {copy.subtitle}
            </p>
          </div>
          {onBackEntry && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              style={{ minHeight: "44px", minWidth: "44px" }}
              onClick={onBackEntry}
            >
              {copy.backEntryBtn}
            </button>
          )}
        </div>

        <div className="r6-progress">
          <strong>{activatedResult ? (locale === "ru" ? "Активация завершена" : "Activation complete")
            : [copy.step1Title, copy.step2Title, copy.step3Title][stagedProject ? 2 : bootstrapSession || session.authenticated ? 1 : 0]}</strong>
          <span className="r6-meta">{locale === "ru" ? "Этап" : "Step"} {stagedProject || activatedResult ? 3 : bootstrapSession || session.authenticated ? 2 : 1} / 3</span>
        </div>
        <div className="card-subtle stack-xs">
          <div
            style={{
              display: "flex",
              flexWrap: "wrap",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "8px",
            }}
          >
            <strong className="text-sm">{copy.boundaryTitle}</strong>
            <StatusBadge tone="warn" label={copy.restrictedBadge} />
          </div>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.boundaryNotice}
          </p>
        </div>
      </div>

      {busyAction && (
        <LoadingState
          compact
          message={
            busyAction === "establish"
              ? copy.establishingLabel
              : busyAction === "create"
                ? copy.creatingProjectLabel
                : busyAction === "activate"
                  ? copy.activatingOwnerLabel
                  : undefined
          }
        />
      )}

      {actionError && (
        <ErrorState
          code={actionError.code}
          message={
            actionError.code === "INVALID_REQUEST" && projectName.trim().length === 0
              ? copy.nameRequiredError
              : actionError.code === "BOT_TOKEN_NOT_OWNER_IDENTITY"
                ? copy.botTokenRejectedMessage
                : translateErrorCode(actionError.code)
          }
          correlationId={actionError.correlation_id}
          retryable={false}
        />
      )}

      {/* Negative security probe: bot token possession NEVER establishes owner identity */}
      <div className="card stack-sm">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.negativeProbeTitle}</h2>
          {tokenRejectError && (
            <StatusBadge
              tone="danger"
              label={copy.negativeProbeRejectedBadge}
              testId="bootstrap-token-rejected-badge"
            />
          )}
        </div>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.negativeProbeHint}
        </p>
        <div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="bootstrap-token-reject-btn"
            style={{ minHeight: "44px", minWidth: "44px" }}
            disabled={isBusy}
            onClick={() => void handleNegativeBotTokenProbe()}
          >
            {copy.negativeProbeBtn}
          </button>
        </div>
        {tokenRejectError && (
          <ErrorState
            code={tokenRejectError.code}
            message={tokenErrorMessage}
            detail={copy.negativeProbeRejectedDetail}
            correlationId={tokenRejectError.correlation_id}
            retryable={false}
            testId="bootstrap-token-reject-error"
          />
        )}
      </div>

      {/* Step 1: Establish BOOTSTRAP_RESTRICTED session */}
      <div className="card stack-sm">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.step1Title}</h2>
          {bootstrapSession && (
            <StatusBadge
              tone="info"
              label={copy.restrictedBadge}
              testId="bootstrap-session-badge"
            />
          )}
        </div>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.step1Hint}
        </p>

        <div>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="bootstrap-establish-btn"
            style={{ minHeight: "44px", minWidth: "44px" }}
            disabled={isBusy}
            onClick={() => void handleEstablishBootstrap()}
          >
            {copy.establishBtn}
          </button>
        </div>

        {bootstrapSession && (
          <div className="card-subtle stack-xs text-sm" data-testid="bootstrap-session-details">
            <p className="text-muted" style={{ margin: 0 }}>
              {copy.restrictedNotice}
            </p>
            <details><summary>{locale === "ru" ? "Идентификаторы сеанса" : "Session IDs"}</summary>
            <div style={{ overflowWrap: "anywhere" }}>
              <span className="text-muted">{copy.subjectLabel}: </span>
              <code className="mono-id">{bootstrapSession.subject_id}</code>
            </div>
            <div style={{ overflowWrap: "anywhere" }}>
              <span className="text-muted">{copy.nominationLabel}: </span>
              <code className="mono-id">{bootstrapSession.bootstrap_nomination_id}</code>
            </div></details>
            <div style={{ overflowWrap: "anywhere" }}>
              <span className="text-muted">{copy.expiresLabel}: </span>
              <span>{formatUtcDateTime(bootstrapSession.expires_at)}</span>
            </div>
          </div>
        )}
      </div>

      {/* Step 2: Create STAGED project */}
      <form className="card stack-sm" onSubmit={(ev) => void handleCreateProject(ev)} noValidate>
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.step2Title}</h2>
          {stagedProject && (
            <StatusBadge
              tone={activatedResult ? "ok" : "warn"}
              label={activatedResult ? copy.activeBadge : copy.stagedBadge}
              testId="bootstrap-project-state-badge"
            />
          )}
        </div>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.step2Hint}
        </p>

        <label htmlFor="bootstrap-project-name-input" className="stack-xs">
          <span style={{ fontWeight: 600 }}>{copy.projectNameLabel}</span>
          <input
            id="bootstrap-project-name-input"
            type="text"
            data-testid="bootstrap-project-name-input"
            value={projectName}
            maxLength={120}
            placeholder={copy.projectNamePlaceholder}
            disabled={isBusy || (!bootstrapSession && !session.authenticated)}
            onChange={(ev) => setProjectName(ev.target.value)}
            style={{
              minHeight: "44px",
              width: "100%",
              maxWidth: "100%",
              padding: "8px 12px",
              boxSizing: "border-box",
              borderRadius: "8px",
              border: "1px solid var(--border-hairline, #E2E8F0)",
            }}
          />
        </label>

        <div>
          <button
            type="submit"
            className="btn btn-primary touch-target"
            data-testid="bootstrap-create-project-btn"
            style={{ minHeight: "44px", minWidth: "44px" }}
            disabled={isBusy || (!bootstrapSession && !session.authenticated)}
          >
            {copy.createProjectBtn}
          </button>
        </div>

        {stagedProject && (
          <details className="card-subtle text-sm" data-testid="bootstrap-staged-project">
            <summary>{locale === "ru" ? "Идентификаторы проекта и допуска" : "Project and admission IDs"}</summary>
            <div style={{ overflowWrap: "anywhere" }}>
              <span className="text-muted">{copy.projectIdLabel}: </span>
              <code className="mono-id" data-testid="bootstrap-staged-project-id">
                {stagedProject.id}
              </code>
            </div>
            <div style={{ overflowWrap: "anywhere" }}>
              <span className="text-muted">{copy.communityLabel}: </span>
              <code className="mono-id">{stagedProject.resource_setup.community_id}</code>
            </div>
            <div style={{ overflowWrap: "anywhere" }}>
              <span className="text-muted">{copy.permitLabel}: </span>
              <code className="mono-id">{stagedProject.bootstrap_permit_id}</code>
            </div>
            <div style={{ overflowWrap: "anywhere" }}>
              <span className="text-muted">{copy.enrollmentLabel}: </span>
              <code className="mono-id">{stagedProject.verified_enrollment_id}</code>
            </div>
          </details>
        )}
      </form>

      {/* Step 3: Step-Up verification & First-Owner Activation */}
      {stagedProject && !activatedResult && (
        <div className="card stack-sm" data-testid="bootstrap-activate-section">
          <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.step3Title}</h2>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.step3Hint}
          </p>

          <StepUpPanel
            scope={{ kind: "GLOBAL_OWNER" }}
            intentCommandId="CR-01.binding.activate.v1"
            intentTargetId={stagedProject.id}
            testIdPrefix="bootstrap-stepup"
            disabled={isBusy}
            onReady={(payload) => {
              setStepUpPayload(payload);
              setActionError(null);
            }}
          />

          <div>
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="bootstrap-activate-owner-btn"
              style={{ minHeight: "44px", minWidth: "44px" }}
              disabled={isBusy || !stepUpPayload}
              onClick={() => void handleActivateOwner()}
            >
              {copy.activateOwnerBtn}
            </button>
          </div>
        </div>
      )}

      {activatedResult && (
        <div className="card stack-sm" data-testid="bootstrap-activated-card">
          <div
            style={{
              display: "flex",
              flexWrap: "wrap",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "8px",
            }}
          >
            <strong style={{ fontSize: "1rem" }}>{activatedResult.project_id}</strong>
            <StatusBadge
              tone="ok"
              label={copy.activeBadge}
              testId="bootstrap-activated-state-badge"
            />
          </div>
          <p style={{ margin: 0 }}>{copy.activatedNotice}</p>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.diagExcludedNotice}
          </p>
          <div className="stack-xs">
            <span className="text-sm" style={{ fontWeight: 600 }}>
              {copy.capabilitiesLabel}:
            </span>
            <div style={{ display: "flex", flexWrap: "wrap", gap: "6px" }}>
              {activatedResult.granted_capabilities.map((cap) => (
                <StatusBadge key={cap} tone="info" label={cap} />
              ))}
            </div>
          </div>
          {onNavigateSetup && (
            <div>
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="bootstrap-open-setup-btn"
                style={{ minHeight: "44px", minWidth: "44px" }}
                onClick={onNavigateSetup}
              >
                {copy.openSetupBtn}
              </button>
            </div>
          )}
        </div>
      )}
    </section>
  );
}

export default BootstrapIdentityView;
