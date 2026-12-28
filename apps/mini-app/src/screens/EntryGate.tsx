/**
 * DEV-25 S2: EntryGate Screen (`/app/` and `/app/entry`).
 *
 * - Establishes real server sessions via `CR-02.session.establish.v1`.
 * - Renders `data-testid="persona-select"` ONLY with server-confirmed loopback `SYNTHETIC_ADAPTER`
 *   mode and clearly badges it `SYNTHETIC TEST ADAPTER`.
 * - Never grants client privileges; allows public read-only visitor entry
 *   with empty `permitted_actions`.
 */
import { useState, type FormEvent } from "react";
import { FirstOwnerAdmission } from "../components/FirstOwnerAdmission";
import type { PresentationRole, SyntheticPersona } from "../api/types";
import { useI18n } from "../i18n";
import { DEV26_SHELL_COPY_EN } from "../i18n/en";
import { DEV26_SHELL_COPY_RU } from "../i18n/ru";
import { useSession } from "../state/sessionContext";

export interface EntryGateProps {
  readonly onAuthenticated?: (roleHint?: PresentationRole) => void;
  readonly onContinueVisitor?: (tenantId?: string, communityId?: string) => void;
  readonly onOpenBootstrap?: () => void;
}

const PERSONA_OPTIONS: ReadonlyArray<{
  readonly value: SyntheticPersona;
  readonly roleHint: PresentationRole;
  readonly labelSuffix: string;
}> = [
  { value: "owner", roleHint: "OWNER", labelSuffix: "owner" },
  { value: "owner_with_diag", roleHint: "OWNER", labelSuffix: "owner + diagnostics.read" },
  { value: "admin", roleHint: "ADMIN", labelSuffix: "admin" },
  { value: "moderator", roleHint: "MODERATOR", labelSuffix: "moderator" },
  { value: "member", roleHint: "MEMBER", labelSuffix: "member" },
  { value: "applicant", roleHint: "APPLICANT", labelSuffix: "applicant" },
  { value: "foreign_owner", roleHint: "OWNER", labelSuffix: "foreign tenant owner" },
  { value: "bootstrap_owner", roleHint: "OWNER", labelSuffix: "bootstrap owner" },
  { value: "invitee", roleHint: "MEMBER", labelSuffix: "invitee" },
  { value: "approver", roleHint: "OWNER", labelSuffix: "approver" },
  { value: "analytics_only_admin", roleHint: "ADMIN", labelSuffix: "analytics-only admin" },
  { value: "privacy_agent", roleHint: "ADMIN", labelSuffix: "OP privacy agent" },
];

function roleHintForPersona(persona: SyntheticPersona): PresentationRole {
  const found = PERSONA_OPTIONS.find((item) => item.value === persona);
  return found ? found.roleHint : "APPLICANT";
}

export function EntryGate({
  onAuthenticated,
  onContinueVisitor,
  onOpenBootstrap,
}: EntryGateProps) {
  const { locale, t, formatUtcDateTime, translateErrorCode } = useI18n();
  const shellCopy = locale === "ru" ? DEV26_SHELL_COPY_RU : DEV26_SHELL_COPY_EN;
  const {
    authenticated,
    loading,
    subjectId,
    expiresAt,
    bridgeSource,
    runtimeEnvironment,
    providerBootstrap,
    providerBootstrapAvailable,
    providerClientState,
    providerNominationReady,
    beginProviderBootstrap,
    launchProviderLogin,
    readProviderBootstrapStatus,
    bindProviderBootstrap,
    consumeProviderBootstrap,
    syntheticEntryAvailable,
    ownerBootstrapRequired,
    nativeBootstrapSession,
    nativeProjectSetup,
    bootstrapContextRef,
    firstOwner,
    firstOwnerReview,
    runFirstOwner,
    nativeTenantAdmitted,
    createNativeProject,
    nativeRegistration,
    nativeByobSetup,
    confirmNativeCustody,
    confirmNativeBindingStage,
    confirmNativeControl,
    confirmNativeBindingActivation,
    nativeReviewerApprovalId,
    confirmNativeRegistration,
    proveNativeRegistration,
    consumeNativeRegistration,
    approveNativeRegistration,
    readSession,
    sessionExpiredNotice,
    lastError,
    lastCorrelationId,
    establishWithPersona,
    establishWithTelegram,
    bootstrapOwner,
    revokeSession,
  } = useSession();

  const [selectedPersona, setSelectedPersona] = useState<SyntheticPersona>("owner");
  const [submitting, setSubmitting] = useState<boolean>(false);
  const [nativeProjectName, setNativeProjectName] = useState("");
  const [firstCredential, setFirstCredential] = useState("");
  const [reviewContext, setReviewContext] = useState("");
  const [reviewProject, setReviewProject] = useState("");
  const [reviewEnrollment, setReviewEnrollment] = useState("");
  const [firstReviewApproval, setFirstReviewApproval] = useState("");
  const [firstReviewCredential, setFirstReviewCredential] = useState("");
  const [resourceName, setResourceName] = useState("");
  const [resourceType, setResourceType] = useState<"GROUP" | "CHANNEL">("GROUP");
  const [providerChatId, setProviderChatId] = useState("");
  const [ownerFactorId, setOwnerFactorId] = useState("");
  const [ownerCredential, setOwnerCredential] = useState("");
  const [reviewApprovalId, setReviewApprovalId] = useState("");
  const [reviewCredential, setReviewCredential] = useState("");
  const [custodyToken, setCustodyToken] = useState("");
  const [controlChatId, setControlChatId] = useState("");

  const isSynthetic = syntheticEntryAvailable && runtimeEnvironment === "synthetic"
    && bridgeSource === "SYNTHETIC_ADAPTER";
  const isTelegram = bridgeSource === "TELEGRAM_WEBAPP";
  const browser = !isSynthetic && !isTelegram;
  const ordinaryEntry = !authenticated && !nativeBootstrapSession && !nativeProjectSetup && !providerBootstrap;
  const isBusy = loading || submitting;
  const canPrepareNativeAction = !nativeRegistration
    || nativeRegistration.phase === "REGISTERED" || nativeRegistration.phase === "COMPLETED";

  const handleSubmit = async (ev: FormEvent) => {
    ev.preventDefault();
    if (isBusy) {
      return;
    }
    setSubmitting(true);
    try {
      if (isSynthetic) {
        const ok = await establishWithPersona(selectedPersona);
        if (ok) {
          onAuthenticated?.(roleHintForPersona(selectedPersona));
        }
        return;
      }
      if (isTelegram && !ownerBootstrapRequired) {
        const ok = await establishWithTelegram();
        if (ok) onAuthenticated?.();
      }
    } finally {
      setSubmitting(false);
    }
  };

  const handleOwnerBootstrap = async () => {
    if (isBusy) return;
    setSubmitting(true);
    try {
      if (await bootstrapOwner()) onAuthenticated?.();
    } finally {
      setSubmitting(false);
    }
  };

  const handleLogout = async () => {
    if (isBusy) {
      return;
    }
    await revokeSession();
  };

  return (
    <section
      className="stack-md r6-entry"
      data-testid="entry-card"
      aria-labelledby="entry-heading"
    >
      {browser ? (
        <div className="card stack-sm">
          <h1 id="entry-heading">{ordinaryEntry ? (locale === "ru" ? "Вход через Telegram" : "Sign in with Telegram") : t.entry.title}</h1>
          {loading ? <p role="status">{t.states.ui.loading}</p> : (
            <div className="stack-sm" data-testid="telegram-open-notice">
              <p style={{ margin: 0 }}>{locale === "ru"
                ? "Откройте @GenezisPlatformBot и запустите мини-приложение."
                : "Open @GenezisPlatformBot and launch the Mini App."}</p>
              <a className={ordinaryEntry ? "btn btn-primary touch-target" : "btn btn-secondary touch-target"} href="https://t.me/GenezisPlatformBot">
                {locale === "ru" ? "Открыть Telegram" : "Open Telegram"}
              </a>
              <a className="touch-target text-sm" style={{display:"flex", alignItems:"center"}} href="https://genezis-platform.jcmir.ru/app/">
                {locale === "ru" ? "Прямая ссылка на приложение" : "Direct app link"}
              </a>
            </div>
          )}
        </div>
      ) : (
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
          <div>
            <h1 id="entry-heading" style={{ margin: 0, fontSize: "1.25rem" }}>
              {t.entry.title}
            </h1>
            <p className="text-muted" style={{ margin: "4px 0 0" }}>
              {t.entry.subtitle}
            </p>
          </div>
          {isSynthetic && (
            <span className="status-badge status-badge--info" role="status">
              <span aria-hidden="true" style={{ marginRight: "6px", fontWeight: 700 }}>
                i
              </span>
              {t.app.syntheticBadge}
            </span>
          )}
          {isTelegram && (
            <span className="status-badge status-badge--ok" role="status">
              <span aria-hidden="true" style={{ marginRight: "6px", fontWeight: 700 }}>
                ✓
              </span>
              {t.app.telegramNativeBadge}
            </span>
          )}

        </div>

        <p className="text-muted" style={{ margin: 0, fontSize: "0.9rem" }}>
          {t.entry.telegramLaunchHint}
        </p>
      </div>
      )}

      {sessionExpiredNotice && (
        <div className="card state-panel state-panel--warn" role="alert">
          <p style={{ margin: 0 }}>{t.entry.sessionExpiredNotice}</p>
        </div>
      )}

      {lastError?.offline && (
        <div className="card state-panel state-panel--warn" data-testid="state-offline" role="alert">
          <p style={{ margin: 0 }}>{t.states.ui.offlineLimited}</p>
        </div>
      )}

      {lastError?.unknown && (
        <div className="card state-panel state-panel--warn" data-testid="state-unknown" role="alert">
          <p style={{ margin: "0 0 6px" }}>{t.states.ui.unknown}</p>
          <p className="text-muted" style={{ margin: 0 }}>
            {t.states.ui.noRetryOnUnknown}
          </p>
        </div>
      )}

      {lastError && !lastError.offline && !lastError.unknown && (
        <div className="card state-panel state-panel--danger" data-testid="state-error" role="alert">
          <p style={{ margin: "0 0 6px", fontWeight: 600 }}>
            {translateErrorCode(lastError.code)}
          </p>
          {lastCorrelationId && (
            <p
              className="text-muted"
              style={{ margin: 0, overflowWrap: "anywhere" }}
              data-testid="error-correlation-id"
            >
              {t.states.ui.correlationId}: {lastCorrelationId}
            </p>
          )}
        </div>
      )}

      {ownerBootstrapRequired && isTelegram && (
        <div className="card stack-sm" data-testid="owner-bootstrap-card">
          <p style={{ margin: 0 }}>
            {locale === "ru"
              ? "Сервер подтвердил Telegram-сессию. Для первого владельца требуется явная инициализация."
              : "The server verified your Telegram session. Initialize the first owner explicitly."}
          </p>
          <button
            type="button"
            data-testid="owner-bootstrap-btn"
            className="btn btn-primary touch-target"
            disabled={isBusy}
            onClick={() => void handleOwnerBootstrap()}
          >
            {isBusy ? t.states.ui.loading : "Owner Bootstrap"}
          </button>
        </div>
      )}

      {runtimeEnvironment === "pilot" && !nativeBootstrapSession && !nativeProjectSetup && (
        <details className="card" data-testid="provider-bootstrap-entry"
          open={!browser || !!providerBootstrap}>
          <summary style={{ cursor: "pointer", fontWeight: 550 }}>
            {locale === "ru" ? "Служебный вход первого владельца" : "First owner setup"}
          </summary>
          <div className="stack-sm">
          {providerBootstrapAvailable && (
            <p className="text-muted" style={{ margin: 0 }}>
              {locale === "ru" ? "Для первичной настройки платформы. Вход открывает ограниченный сеанс и сам по себе не даёт прав владельца."
                : "For initial platform setup. Signing in opens a restricted session and does not grant owner access."}
            </p>
          )}
          {!providerBootstrapAvailable && (
            <p role="status" style={{ margin: 0 }}>
              {locale === "ru" ? "Подтверждённый вход владельца пока недоступен." : "Verified owner sign-in is currently unavailable."}
            </p>
          )}
          {providerBootstrapAvailable && (!providerBootstrap || ["EXPIRED", "REVOKED", "CONSUMED"].includes(providerBootstrap.state)) && (
            <button type="button" className="btn btn-primary touch-target" data-testid="provider-bootstrap-begin"
              disabled={isBusy || !providerBootstrapAvailable} onClick={() => void beginProviderBootstrap()}>
              {locale === "ru" ? "Начать подтверждённый вход" : "Begin verified sign-in"}
            </button>
          )}
          {providerBootstrap && (
            <>
              <p role="status" data-testid="provider-bootstrap-state">{({
                ISSUED: ["Ожидается вход", "Awaiting sign-in"],
                VERIFIED: ["Вход подтверждён", "Sign-in verified"],
                BOUND: ["Подтверждение привязано", "Verification linked"],
                CONSUMED: ["Подтверждение использовано", "Verification used"],
                EXPIRED: ["Срок подтверждения истёк", "Verification expired"],
                REVOKED: ["Подтверждение отозвано", "Verification revoked"],
                UNKNOWN: ["Статус уточняется", "Status unknown"],
              })[providerBootstrap.state][locale === "ru" ? 0 : 1]}</p>
              {providerBootstrap.state === "ISSUED" && (
                <>
                  {providerClientState !== "READY" && (
                    <p role="status" style={{ margin: 0 }}>
                      {providerClientState === "LOADING"
                        ? (locale === "ru" ? "Загрузка Telegram Login…" : "Loading Telegram Login…")
                        : (locale === "ru" ? "Клиент Telegram Login для этого окна недоступен." : "Telegram Login is unavailable for this window.")}
                    </p>
                  )}
                  <button type="button" className="btn btn-primary touch-target" data-testid="provider-bootstrap-login"
                    disabled={isBusy || providerClientState !== "READY"} onClick={() => void launchProviderLogin()}>
                    {locale === "ru" ? "Войти через Telegram Login" : "Sign in with Telegram Login"}
                  </button>
                </>
              )}
              {!["EXPIRED", "REVOKED", "CONSUMED"].includes(providerBootstrap.state) && (
                <button type="button" className="btn btn-secondary touch-target" data-testid="provider-bootstrap-status"
                  disabled={isBusy} onClick={() => void readProviderBootstrapStatus()}>
                  {locale === "ru" ? "Проверить состояние входа" : "Check sign-in status"}
                </button>
              )}
              {providerBootstrap.state === "VERIFIED" && (
                <button type="button" className="btn btn-primary touch-target" data-testid="provider-bootstrap-bind"
                  disabled={isBusy || !providerNominationReady} onClick={() => void bindProviderBootstrap()}>
                  {locale === "ru" ? "Продолжить подтверждённый вход" : "Continue verified sign-in"}
                </button>
              )}
              {providerBootstrap.state === "BOUND" && (
                <button type="button" className="btn btn-primary touch-target" data-testid="provider-bootstrap-consume"
                  disabled={isBusy} onClick={() => void consumeProviderBootstrap()}>
                  {locale === "ru" ? "Установить ограниченную сессию" : "Establish restricted session"}
                </button>
              )}
            </>
          )}
          </div>
        </details>
      )}

      {runtimeEnvironment === "pilot" && subjectId && (
        <section className="card stack-sm" data-testid="first-owner-reviewer">
          <h2>{locale === "ru" ? "Служебное подтверждение · независимый проверяющий" : "Staff verification · independent reviewer"}</h2>
          <p>{locale === "ru" ? "Используйте отдельное окно с действительной сессией проверяющего. Сервер проверяет личность и право подтверждения." : "Use a separate window with the reviewer's current session. The server verifies identity and approval authority."}</p>
          <form className="stack-sm" onSubmit={(event) => {
            event.preventDefault();
            if (isBusy || !firstReviewCredential) return;
            const credential = firstReviewCredential; setFirstReviewCredential("");
            void runFirstOwner("review_first", { contextRef: reviewContext, credential });
          }}>
            <label>{locale === "ru" ? "Контекст владельца из его окна" : "Owner context from their window"}
              <input value={reviewContext} maxLength={256} required autoComplete="off" onChange={(e) => setReviewContext(e.target.value)} />
            </label>
            <label>{locale === "ru" ? "Секрет фактора проверяющего" : "Reviewer factor credential"}
              <input type="password" autoComplete="off" value={firstReviewCredential} maxLength={4096}
                onChange={(e) => setFirstReviewCredential(e.target.value)} />
            </label>
            <button type="submit" className="btn btn-secondary touch-target" disabled={isBusy || !reviewContext || !firstReviewCredential}>
              {locale === "ru" ? "Разрешить регистрацию первого фактора" : "Admit first factor enrollment"}
            </button>
            <label>{locale === "ru" ? "Проект из окна владельца" : "Project from owner's window"}
              <input value={reviewProject} maxLength={256} onChange={(e) => setReviewProject(e.target.value)} />
            </label>
            <label>Enrollment ID<input value={reviewEnrollment} maxLength={256} onChange={(e) => setReviewEnrollment(e.target.value)} /></label>
            <label>Approval ID<input value={firstReviewApproval} maxLength={256} onChange={(e) => setFirstReviewApproval(e.target.value)} /></label>
            <button type="button" className="btn btn-secondary touch-target"
              disabled={isBusy || !reviewContext || !reviewProject || !reviewEnrollment || !firstReviewApproval || !firstReviewCredential}
              onClick={() => {
                const credential = firstReviewCredential; setFirstReviewCredential("");
                void runFirstOwner("approve", { contextRef: reviewContext, projectId: reviewProject,
                  enrollmentId: reviewEnrollment, approvalId: firstReviewApproval, credential });
              }}>{locale === "ru" ? "Подтвердить активацию владельца" : "Approve owner activation"}</button>
          </form>
          {firstOwnerReview?.admissionId && <p style={{ overflowWrap: "anywhere" }}>Admission ID: {firstOwnerReview.admissionId}</p>}
          {firstOwnerReview?.approvalId && <p style={{ overflowWrap: "anywhere" }}>APPROVED: {firstOwnerReview.approvalId}</p>}
        </section>
      )}

      {(nativeBootstrapSession || nativeProjectSetup) && (
        <div className="card stack-sm" data-testid="native-project-setup">
          <h2 style={{ margin: 0, fontSize: "1rem" }}>
            {locale === "ru" ? "Первый проект" : "First project"}
          </h2>
          {!nativeProjectSetup && nativeBootstrapSession && (
            <form className="stack-sm" onSubmit={(event) => {
              event.preventDefault();
              if (!isBusy) void createNativeProject(nativeProjectName);
            }}>
              <label htmlFor="native-project-name">
                {locale === "ru" ? "Название проекта" : "Project name"}
              </label>
              <input id="native-project-name" data-testid="native-project-name"
                value={nativeProjectName} maxLength={120} required disabled={isBusy}
                onChange={(event) => setNativeProjectName(event.target.value)} />
              <button type="submit" className="btn btn-primary touch-target"
                data-testid="native-project-create" disabled={isBusy || !nativeProjectName.trim() || firstOwner?.phase === "UNKNOWN"}>
                {locale === "ru" ? "Создать проект" : "Create project"}
              </button>
            </form>
          )}
          {nativeProjectSetup && (
            <>
              <details><summary>{locale === "ru" ? "Идентификаторы для проверки" : "IDs for verification"}</summary>
              <dl className="stack-xs" style={{ margin: 0, overflowWrap: "anywhere" }}>
                <dt>{locale === "ru" ? "Проект" : "Project"}</dt>
                <dd data-testid="native-project-id">{nativeProjectSetup.projectId}</dd>
                <dt>{locale === "ru" ? "Сообщество" : "Community"}</dt>
                <dd data-testid="native-community-id">{nativeProjectSetup.communityId}</dd>
              </dl></details>
              {nativeProjectSetup.resourceId ? (
                <p role="status" data-testid="native-primary-resource-registered" style={{ overflowWrap: "anywhere" }}>
                  {locale === "ru" ? "Основной ресурс зарегистрирован: " : "Primary resource registered: "}
                  {nativeProjectSetup.resourceId}
                </p>
              ) : <p role="status" data-testid="native-primary-resource-pending" style={{ margin: 0 }}>
                {locale === "ru"
                  ? "Основной ресурс ещё не зарегистрирован. Назначение ресурса требует завершённого вступления владельца и отдельного подтверждения действия."
                  : "The primary resource is not registered. Registration requires completed owner admission and separate action confirmation."}
              </p>}
              {!nativeTenantAdmitted && firstOwner && (
                <section className="stack-sm" data-testid="first-owner-enrollment">
                  <p role="status">{({
                    CREATED: ["Допуск первого владельца", "First owner admission"],
                    ENROLLING: ["Регистрация фактора", "Factor enrollment"],
                    FACTOR_READY: ["Фактор зарегистрирован", "Factor enrolled"],
                    CONFIRMED: ["Подтвердите владение фактором", "Prove factor possession"],
                    PROVED: ["Нужно независимое подтверждение", "Independent approval required"],
                    ACTIVE: ["Владелец активирован", "Owner activated"],
                    UNKNOWN: ["Статус неизвестен", "Status unknown"],
                  })[firstOwner.phase][locale === "ru" ? 0 : 1]}</p>
                  {firstOwner.phase !== "CREATED" && bootstrapContextRef && <p style={{ overflowWrap: "anywhere" }}>{locale === "ru" ? "Контекст для независимого проверяющего: " : "Context for independent reviewer: "}{bootstrapContextRef}</p>}
                  {firstOwner.enrollmentId && <p style={{ overflowWrap: "anywhere" }}>Enrollment ID: {firstOwner.enrollmentId}</p>}
                  {firstOwner.approvalId && <p style={{ overflowWrap: "anywhere" }}>Approval ID: {firstOwner.approvalId}</p>}
                  <FirstOwnerAdmission ru={locale === "ru"} busy={isBusy} />
                  {(firstOwner.phase === "ENROLLING" || firstOwner.phase === "CONFIRMED") && <form className="stack-sm" onSubmit={(event) => {
                    event.preventDefault(); if (isBusy || !firstCredential) return;
                    const credential = firstCredential; setFirstCredential("");
                    void runFirstOwner(firstOwner.phase === "ENROLLING" ? "complete_factor" : "prove", { credential });
                  }}>
                    <label>{locale === "ru" ? "Секрет фактора владельца" : "Owner factor credential"}
                      <input type="password" autoComplete="off" value={firstCredential} maxLength={4096} required onChange={(e) => setFirstCredential(e.target.value)} />
                    </label>
                    <button className="btn btn-primary touch-target" disabled={isBusy || !firstCredential}>
                      {firstOwner.phase === "ENROLLING" ? (locale === "ru" ? "Зарегистрировать фактор" : "Complete factor enrollment") : (locale === "ru" ? "Доказать владение фактором" : "Prove factor possession")}
                    </button>
                  </form>}
                  {firstOwner.phase === "FACTOR_READY" && <button className="btn btn-primary touch-target" disabled={isBusy}
                    onClick={() => void runFirstOwner("confirm")}>{locale === "ru" ? "Подтвердить действие активации" : "Confirm activation action"}</button>}
                  {firstOwner.phase === "PROVED" && <>
                    <p>{locale === "ru" ? "Передайте проверяющему контекст, проект, Enrollment ID и Approval ID. Продолжите после его независимого подтверждения." : "Give the reviewer the context, project, Enrollment ID and Approval ID. Continue after their independent approval."}</p>
                    <button className="btn btn-primary touch-target" disabled={isBusy} onClick={() => void runFirstOwner("activate")}>
                      {locale === "ru" ? "Активировать после подтверждения проверяющего" : "Activate after reviewer approval"}
                    </button>
                  </>}
                  {firstOwner.phase === "UNKNOWN" && <p role="alert">{locale === "ru" ? "Результат неизвестен. Не повторяйте действие; требуется проверка состояния на сервере." : "Outcome unknown. Do not repeat the action; server reconciliation is required."}</p>}
                </section>
              )}
              {!nativeTenantAdmitted && (
                <button type="button" className="btn btn-secondary touch-target" disabled={isBusy}
                  data-testid="native-admission-refresh" onClick={() => void readSession()}>
                  {locale === "ru" ? "Проверить текущую сессию после подтверждения" : "Check session after confirmation"}
                </button>
              )}
              {nativeTenantAdmitted && nativeProjectSetup.resourceId && (
                <button type="button" className="btn btn-primary touch-target" disabled={isBusy}
                  data-testid="native-project-continue" onClick={() => onAuthenticated?.()}>
                  {t.app.nav.home}
                </button>
              )}
            </>
          )}
        </div>
      )}

      {runtimeEnvironment === "pilot" && nativeTenantAdmitted && nativeProjectSetup
        && (!nativeProjectSetup.resourceId || (nativeByobSetup && !nativeByobSetup.active)) && (
        <div className="card stack-sm" data-testid="native-registration-wizard">
          <h2 style={{ margin: 0, fontSize: "1rem" }}>
            {locale === "ru" ? "Подключение основного ресурса и бота" : "Connect primary resource and bot"}
          </h2>
          {canPrepareNativeAction && !nativeProjectSetup.resourceId && (
            <form className="stack-sm" onSubmit={(event) => {
              event.preventDefault();
              if (!isBusy) void confirmNativeRegistration({ name: resourceName, resource_type: resourceType,
                ...(providerChatId.trim() ? { provider_chat_id: providerChatId.trim() } : {}) });
            }}>
              <label htmlFor="native-resource-name">{locale === "ru" ? "Название" : "Name"}</label>
              <input id="native-resource-name" data-testid="native-resource-name" value={resourceName}
                maxLength={120} required disabled={isBusy} onChange={(event) => setResourceName(event.target.value)} />
              <label htmlFor="native-resource-type">{locale === "ru" ? "Тип ресурса" : "Resource type"}</label>
              <select id="native-resource-type" value={resourceType} disabled={isBusy}
                onChange={(event) => setResourceType(event.target.value as "GROUP" | "CHANNEL")}>
                <option value="GROUP">GROUP</option><option value="CHANNEL">CHANNEL</option>
              </select>
              <label htmlFor="native-chat-id">{locale === "ru" ? "Telegram chat ID (необязательно)" : "Telegram chat ID (optional)"}</label>
              <input id="native-chat-id" value={providerChatId} maxLength={128} disabled={isBusy}
                onChange={(event) => setProviderChatId(event.target.value)} />
              <button type="submit" className="btn btn-primary touch-target" data-testid="native-register-confirm"
                disabled={isBusy || !resourceName.trim()}>
                {locale === "ru" ? "Подтвердить действие" : "Confirm action"}
              </button>
            </form>
          )}
          {canPrepareNativeAction && nativeProjectSetup.resourceId && nativeByobSetup && (
            <>
              {!nativeByobSetup.custodyReceiptId ? (
                <form className="stack-sm" autoComplete="off" onSubmit={(event) => {
                  event.preventDefault();
                  if (isBusy) return;
                  const token = custodyToken;
                  setCustodyToken("");
                  void confirmNativeCustody(token);
                }}>
                  <label htmlFor="native-custody-token">{locale === "ru" ? "Токен подключаемого бота" : "Token of the bot being connected"}</label>
                  <input id="native-custody-token" data-testid="native-custody-token" type="password"
                    autoComplete="off" spellCheck={false} value={custodyToken} required disabled={isBusy}
                    onChange={(event) => setCustodyToken(event.target.value)} />
                  <button type="submit" className="btn btn-primary touch-target" data-testid="native-custody-confirm"
                    disabled={isBusy || !custodyToken}>
                    {locale === "ru" ? "Подтвердить передачу в custody" : "Confirm custody intake"}
                  </button>
                </form>
              ) : !nativeByobSetup.bindingId ? (
                <button type="button" className="btn btn-primary touch-target" data-testid="native-stage-confirm"
                  disabled={isBusy} onClick={() => void confirmNativeBindingStage()}>
                  {locale === "ru" ? "Подтвердить подготовку привязки" : "Confirm binding stage"}
                </button>
              ) : !nativeByobSetup.evidenceId ? (
                <form className="stack-sm" onSubmit={(event) => {
                  event.preventDefault();
                  if (!isBusy) void confirmNativeControl(controlChatId.trim());
                }}>
                  <label htmlFor="native-control-chat">{locale === "ru" ? "Telegram chat ID для проверки" : "Telegram chat ID to verify"}</label>
                  <input id="native-control-chat" data-testid="native-control-chat" value={controlChatId}
                    pattern="-[1-9][0-9]*" required disabled={isBusy}
                    onChange={(event) => setControlChatId(event.target.value)} />
                  <button type="submit" className="btn btn-primary touch-target" data-testid="native-control-confirm"
                    disabled={isBusy || !/^-[1-9][0-9]*$/.test(controlChatId.trim())}>
                    {locale === "ru" ? "Подтвердить проверку прав бота" : "Confirm bot control verification"}
                  </button>
                </form>
              ) : (
                <button type="button" className="btn btn-primary touch-target" data-testid="native-activate-confirm"
                  disabled={isBusy} onClick={() => void confirmNativeBindingActivation()}>
                  {locale === "ru" ? "Подтвердить активацию привязки" : "Confirm binding activation"}
                </button>
              )}
            </>
          )}
          {nativeRegistration?.phase === "CONFIRMED" && (
            <form className="stack-sm" autoComplete="off" onSubmit={(event) => {
              event.preventDefault();
              if (isBusy) return;
              const credential = ownerCredential;
              setOwnerCredential("");
              void proveNativeRegistration(ownerFactorId.trim(), credential);
            }}>
              <label htmlFor="native-owner-factor">{locale === "ru" ? "Factor ID из завершённого enrollment" : "Factor ID from completed enrollment"}</label>
              <input id="native-owner-factor" data-testid="native-owner-factor" value={ownerFactorId}
                maxLength={128} required disabled={isBusy} onChange={(event) => setOwnerFactorId(event.target.value)} />
              <label htmlFor="native-owner-credential">{locale === "ru" ? "Credential вашего фактора" : "Your factor credential"}</label>
              <input id="native-owner-credential" data-testid="native-owner-credential" type="password"
                autoComplete="off" spellCheck={false} value={ownerCredential} required disabled={isBusy}
                onChange={(event) => setOwnerCredential(event.target.value)} />
              <button type="submit" className="btn btn-primary touch-target" data-testid="native-register-prove"
                disabled={isBusy || !ownerFactorId.trim() || !ownerCredential}>
                {locale === "ru" ? "Проверить фактор" : "Verify factor"}
              </button>
            </form>
          )}
          {nativeRegistration?.phase === "AWAITING_APPROVAL" && (
            <>
              <p style={{ margin: 0 }}>
                {locale === "ru"
                        ? "Передайте только ID подтверждения независимому проверяющему в отдельном браузере."
                  : "Give only this approval ID to the independent reviewer in their separate browser:"}
              </p>
              <code data-testid="native-register-approval-id" style={{ overflowWrap: "anywhere" }}>{nativeRegistration.approvalId}</code>
              <button type="button" className="btn btn-primary touch-target" data-testid="native-register-consume"
                disabled={isBusy} onClick={() => void consumeNativeRegistration()}>
                    {locale === "ru" ? "Выполнить после одобрения проверяющего" : "Execute after reviewer approval"}
              </button>
            </>
          )}
          {nativeRegistration?.phase === "UNKNOWN" && (
            <p role="alert">{t.states.ui.unknown} {t.states.ui.noRetryOnUnknown}</p>
          )}
        </div>
      )}

      {nativeByobSetup?.active && (
        <div className="card stack-sm" data-testid="native-byob-active" role="status">
          <p style={{ margin: 0 }}>
            {locale === "ru" ? "Сервер подтвердил активацию привязки." : "The server confirmed binding activation."}
          </p>
          <code style={{ overflowWrap: "anywhere" }}>{nativeByobSetup.bindingId}</code>
          <span>OBSERVED_ONLY</span>
        </div>
      )}

      {runtimeEnvironment === "pilot" && authenticated && (
        <div className="card stack-sm" data-testid="native-reviewer-approval">
          <h2 style={{ margin: 0, fontSize: "1rem" }}>
            {locale === "ru" ? "Независимое одобрение" : "Independent approval"}
          </h2>
          <p style={{ margin: 0 }}>
            {locale === "ru"
                  ? "Используйте свой сеанс проверяющего. Здесь передаются только ID подтверждения и секрет вашего фактора."
              : "Use the reviewer's own signed-in session. Only the approval ID and your credential are sent here."}
          </p>
          <form className="stack-sm" autoComplete="off" onSubmit={(event) => {
            event.preventDefault();
            if (isBusy) return;
            const credential = reviewCredential;
            setReviewCredential("");
            void approveNativeRegistration(reviewApprovalId.trim(), credential);
          }}>
            <label htmlFor="native-review-id">Approval ID</label>
            <input id="native-review-id" data-testid="native-review-id" value={reviewApprovalId}
              maxLength={128} required disabled={isBusy} onChange={(event) => setReviewApprovalId(event.target.value)} />
            <label htmlFor="native-review-credential">{locale === "ru" ? "Секрет фактора проверяющего" : "Reviewer factor credential"}</label>
            <input id="native-review-credential" data-testid="native-review-credential" type="password"
              autoComplete="off" spellCheck={false} value={reviewCredential} required disabled={isBusy}
              onChange={(event) => setReviewCredential(event.target.value)} />
            <button type="submit" className="btn btn-primary touch-target" data-testid="native-review-submit"
              disabled={isBusy || !reviewApprovalId.trim() || !reviewCredential}>
              {locale === "ru" ? "Одобрить своим фактором" : "Approve with your factor"}
            </button>
          </form>
          {nativeReviewerApprovalId && (
            <p role="status" data-testid="native-review-approved" style={{ overflowWrap: "anywhere" }}>
              APPROVED: {nativeReviewerApprovalId}
            </p>
          )}
        </div>
      )}

      {authenticated && subjectId ? (
        <div className="card stack-sm">
          <span className="status-badge status-badge--ok" role="status">
            <span aria-hidden="true" style={{ marginRight: "6px", fontWeight: 700 }}>
              ✓
            </span>
            {t.entry.sessionActiveTitle}
          </span>
          <p style={{ margin: 0, overflowWrap: "anywhere" }}>
            <strong>{subjectId}</strong>
          </p>
          {expiresAt && (
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {formatUtcDateTime(expiresAt)}
            </p>
          )}
          <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
            <button
              type="button"
              className="btn btn-primary touch-target"
              style={{ minHeight: "44px", minWidth: "140px", flex: "1 1 140px" }}
              onClick={() => onAuthenticated?.()}
            >
              {t.app.nav.home}
            </button>
            <button
              type="button"
              data-testid="logout-btn"
              className="btn btn-secondary touch-target"
              style={{ minHeight: "44px", minWidth: "120px" }}
              disabled={isBusy}
              onClick={() => void handleLogout()}
            >
              {t.app.nav.logout}
            </button>
          </div>
        </div>
      ) : null}

      {(isSynthetic || (isTelegram && !ownerBootstrapRequired && !nativeBootstrapSession && !authenticated)) && (
      <form className="card stack-sm" onSubmit={(ev) => void handleSubmit(ev)} noValidate>
        {isSynthetic && (
          <>
            <label htmlFor="persona-select" style={{ fontWeight: 600 }}>
              {t.entry.personaLabel}
            </label>
            <select
              id="persona-select"
              data-testid="persona-select"
              value={selectedPersona}
              disabled={isBusy}
              onChange={(ev) => setSelectedPersona(ev.target.value as SyntheticPersona)}
              style={{
                minHeight: "44px",
                width: "100%",
                maxWidth: "100%",
                padding: "8px 12px",
                borderRadius: "8px",
                border: "1px solid var(--border-hairline, #E2E8F0)",
                background: "var(--bg-surface, #FFFFFF)",
                color: "var(--ink-primary, #0F172A)",
                fontSize: "1rem",
              }}
            >
              {PERSONA_OPTIONS.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {t.roles[opt.roleHint].title} ({opt.labelSuffix})
                </option>
              ))}
            </select>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {t.entry.syntheticNotice}
            </p>
          </>
        )}

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          {(isSynthetic || isTelegram) && (
            <button
              type="submit"
              data-testid="entry-submit-btn"
              className="btn btn-primary touch-target"
              style={{ minHeight: "44px", minWidth: "160px", flex: "1 1 160px" }}
              disabled={isBusy}
            >
              {isBusy ? t.states.ui.loading : t.entry.submitBtn}
            </button>
          )}
          {isSynthetic && <button
            type="button"
            data-testid="visitor-continue-btn"
            className="btn btn-secondary touch-target"
            style={{ minHeight: "44px", minWidth: "160px", flex: "1 1 160px" }}
            disabled={isBusy}
            onClick={() => onContinueVisitor?.("proj-alpha", "comm-alpha")}
          >
            {t.entry.continueVisitorBtn}
          </button>}
          {isSynthetic && onOpenBootstrap && (
            <button
              type="button"
              data-testid="entry-bootstrap-btn"
              className="btn btn-secondary touch-target"
              style={{ minHeight: "44px", minWidth: "160px", flex: "1 1 160px" }}
              disabled={isBusy}
              onClick={onOpenBootstrap}
            >
              {shellCopy.entryBootstrapBtn}
            </button>
          )}
        </div>
      </form>
      )}
    </section>
  );
}

export default EntryGate;
