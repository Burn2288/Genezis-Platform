import "../components/S4R6.css";
import "../components/s4.css";
import { MembershipCheck } from "./MembershipCheck";
import { ApplicationSourceControls, type SourceControls } from "./ApplicationSourceControls";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import {
  readFrozenForm,
  readOnboardingProjection,
  startOnboarding,
  resumeOnboarding,
  parseFormText,
  saveOnboardingDraft,
  submitOnboardingSource,
  containsHtmlOrForbiddenControl,
  normalizeNfcTrim,
} from "../api/onboarding";
import { decideAccessRequest, type AccessDecision, type AccessRequestState } from "../api/accessQueue";
import type {
  FormChoiceView,
  FormReadResult,
  HomeReadResult,
  OnboardingSelfProjection,
  SourceSubmitResult,
} from "../api/types";
import { useI18n, type Locale } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { AttributionCaptureSummary } from "../components/AttributionCaptureSummary";
import { EmptyState } from "../components/StateViews";
import { CommunityPage } from "./CommunityPage";
import { CommunityHomeView } from "./CommunityHomeView";
import { OnboardingLandingView } from "./OnboardingLandingView";
import { OnboardingFormView } from "./OnboardingFormView";
import { OnboardingStatusView } from "./OnboardingStatusView";

export type OnboardingWorkspaceStep = "home" | "landing" | "form" | "status";

export interface OnboardingWorkspaceViewProps {
  readonly initialStep?: OnboardingWorkspaceStep;
  readonly initialCommunityId?: string;
  readonly onNavigateOnboarding?: () => void;
  readonly onNavigateForms?: () => void;
  readonly onNavigateSettings?: () => void;
  readonly onBackHome?: () => void;
}

interface CommunityOption {
  readonly id: string;
  readonly labelRu: string;
  readonly labelEn: string;
}

const COMMUNITY_OPTIONS: readonly CommunityOption[] = [
  {
    id: "comm-gamma",
    labelRu: "Сообщество Gamma (comm-gamma)",
    labelEn: "Gamma Community (comm-gamma)",
  },
  {
    id: "comm-alpha",
    labelRu: "Сообщество Alpha (comm-alpha)",
    labelEn: "Alpha Community (comm-alpha)",
  },
];

interface WorkspaceCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly communityLabel: string;
  readonly stepNavLabel: string;
  readonly stepHome: string;
  readonly stepLanding: string;
  readonly stepForm: string;
  readonly stepStatus: string;
  readonly backStepBtn: string;
  readonly noSubmissionTitle: string;
  readonly noSubmissionBody: string;
  readonly gotoLandingBtn: string;
}

const COPY: Record<Locale, WorkspaceCopy> = {
  ru: {
    title: "Сообщество и онбординг участника",
    subtitle:
      "Единый серверный маршрут: главная сообщества, правила, запуск или продолжение анкеты, отправка и статус заявки.",
    communityLabel: "Выбранное сообщество",
    stepNavLabel: "Этапы онбординга",
    stepHome: "Сообщество",
    stepLanding: "Старт / продолжение",
    stepForm: "Анкета",
    stepStatus: "Статус и атрибуция",
    backStepBtn: "Шаг назад",
    noSubmissionTitle: "Нет активной попытки онбординга",
    noSubmissionBody:
      "Перейдите к экрану старта, чтобы начать новую попытку или продолжить сохранённый черновик с сервера.",
    gotoLandingBtn: "Перейти к старту анкеты",
  },
  en: {
    title: "Community & Applicant Onboarding",
    subtitle:
      "Server-backed applicant journey: community home, rules, start or resume onboarding, form submission, and submission status.",
    communityLabel: "Active community",
    stepNavLabel: "Onboarding steps",
    stepHome: "Community",
    stepLanding: "Start / Resume",
    stepForm: "Form",
    stepStatus: "Status & Attribution",
    backStepBtn: "Previous Step",
    noSubmissionTitle: "No active onboarding attempt",
    noSubmissionBody:
      "Open the Start / Resume step to begin a server-backed attempt or resume your saved draft.",
    gotoLandingBtn: "Go to Start / Resume",
  },
};

function resolveInitialCommunity(initialCommunityId?: string): string {
  if (initialCommunityId && initialCommunityId.trim().length > 0) {
    return initialCommunityId.trim();
  }
  return "comm-gamma";
}

/**
 * DEV-27 S9 Unified Applicant & Visitor Onboarding Workspace (`/app/community` & `/app/onboarding`).
 *
 * Composes `CommunityHomeView`, `OnboardingLandingView`, `OnboardingFormView`,
 * `OnboardingStatusView`, and `AttributionCaptureSummary` strictly in memory
 * backed by PostgreSQL server contracts — NEVER persists onboarding answers,
 * choice IDs, `other_text`, or `accepted_rules` to `localStorage`/`sessionStorage`.
 */
export function OnboardingWorkspaceView(props: OnboardingWorkspaceViewProps) {
  const en = useI18n().locale === "en";
  const session = useSession();
  const home = useHome();
  if (!session.operatorUI) return <LegacyWorkspace {...props} />;
  const project = home.activeProject;
  const community = home.homeRead;
  if (
    !project ||
    !community ||
    !session.authenticated ||
    !session.subjectId ||
    home.homeContext?.subject_id !== session.subjectId ||
    home.viewState !== "READY" ||
    home.isOffline ||
    home.lastError ||
    project.state !== "ACTIVE" ||
    !project.project_id ||
    project.project_id !== home.homeContext.active_project_id ||
    !project.community_id ||
    project.community_id !== home.homeContext.active_community_id ||
    project.community_id !== community.community_id ||
    project.community_id !== props.initialCommunityId
  )
    return <p>{en ? "Choose an available community first." : "Сначала выберите доступное сообщество."}</p>;

  const canEdit = props.onNavigateForms && (
    home.hasPermittedAction("CR-04.form.versions.list.v1") ||
    home.hasPermittedAction("CR-04.form.draft.save.v1") ||
    home.hasPermittedAction("CR-04.form.publish.v1")
  );
  const unpublished = community.publication_state === "UNCONFIGURED" &&
    community.onboarding?.state === "NOT_STARTED" && !community.onboarding.submission_id;
  if (props.initialStep === "home") {
    return (
      <>
      <CommunityPage
        key={JSON.stringify([session.sessionKey, project.project_id, community.community_id, en])}
        project={project.project_id}
        community={community.community_id}
        application={props.onNavigateOnboarding}
        settings={props.onNavigateForms}
      />
      {project.presentation_role === "OWNER" && project.project_id.startsWith("ft-project-") &&
        home.hasPermittedAction("CR-04.form.publish.v1") && (
          <ApplicationReview
            key={JSON.stringify([session.sessionKey, project.project_id, community.community_id, en])}
            tenant={project.project_id} community={community.community_id} en={en}
          />
        )}
      </>
    );
  }
  if (unpublished) return (
    <section data-s4r6="" className="at-box">
      <h1>{en ? "My application" : "Моя анкета"}</h1>
      <p>{en ? `The application form for ${community.name} hasn’t been published yet.` : `В сообществе «${community.name}» анкета пока не опубликована.`}</p>
      {canEdit && <button onClick={props.onNavigateForms}>{en ? "Set up form" : "Настроить форму"}</button>}
      <button onClick={() => void home.refreshHome()}>{en ? "Refresh" : "Обновить"}</button>
    </section>
  );
  return (
    <PersonalApplication key={JSON.stringify([session.sessionKey, project.project_id, community.community_id])} tenant={project.project_id} community={community} />
  );
}

function LegacyWorkspace({
  initialStep = "home",
  initialCommunityId,
  onNavigateForms,
  onNavigateSettings,
  onBackHome,
}: OnboardingWorkspaceViewProps) {
  const { locale } = useI18n();
  const copy = COPY[locale];
  const home = useHome();
  const session = useSession();

  const tenantId =
    home.activeProjectId ??
    home.homeContext?.active_project_id ??
    session.defaultTenantId ??
    "proj-alpha";

  const [step, setStep] = useState<OnboardingWorkspaceStep>(initialStep);
  const [selectedCommunityId, setSelectedCommunityId] = useState<string>(() =>
    resolveInitialCommunity(initialCommunityId),
  );
  const [submissionId, setSubmissionId] = useState<string | null>(null);
  const [selfProj, setSelfProj] = useState<OnboardingSelfProjection | null>(
    null,
  );
  const [frozenChoices, setFrozenChoices] = useState<readonly FormChoiceView[]>(
    [],
  );

  useEffect(() => {
    setStep(initialStep);
  }, [initialStep]);

  useEffect(() => {
    if (initialCommunityId && initialCommunityId.trim().length > 0) {
      setSelectedCommunityId(initialCommunityId.trim());
    }
  }, [initialCommunityId]);

  // Synchronize self projection & frozen choices when community or authenticated subject changes.
  const refreshSelfContext = useCallback(
    async (commId: string, preferredSubId?: string | null) => {
      if (!session.authenticated) {
        setSelfProj(null);
        setFrozenChoices([]);
        setSubmissionId(null);
        return;
      }
      try {
        const env = await readOnboardingProjection({
          scope: { kind: "TENANT", tenant_id: tenantId },
          community_id: commId,
          view: "SELF",
          submission_id: preferredSubId ?? undefined,
        });
        const proj = env.result.self ?? null;
        setSelfProj(proj);
        const resolvedSid = proj?.submission_id ?? preferredSubId ?? null;
        if (resolvedSid) {
          setSubmissionId(resolvedSid);
          try {
            const formEnv = await readFrozenForm({
              scope: { kind: "TENANT", tenant_id: tenantId },
              submission_id: resolvedSid,
            });
            setFrozenChoices(formEnv.result.choices);
          } catch {
            setFrozenChoices([]);
          }
        } else {
          setFrozenChoices([]);
        }
      } catch {
        setSelfProj(null);
        setFrozenChoices([]);
      }
    },
    [session.authenticated, tenantId],
  );

  useEffect(() => {
    setSubmissionId(null);
    setSelfProj(null);
    setFrozenChoices([]);
    void refreshSelfContext(selectedCommunityId, null);
  }, [refreshSelfContext, selectedCommunityId, session.subjectId]);

  const handleProjectionLoaded = useCallback(
    (projection: OnboardingSelfProjection | null) => {
      setSelfProj(projection);
      const sid = projection?.submission_id ?? null;
      if (sid) {
        setSubmissionId(sid);
        void (async () => {
          try {
            const formEnv = await readFrozenForm({
              scope: { kind: "TENANT", tenant_id: tenantId },
              submission_id: sid,
            });
            setFrozenChoices(formEnv.result.choices);
          } catch {
            // Keep existing choices on transient error.
          }
        })();
      }
    },
    [selectedCommunityId, tenantId],
  );

  const handleStartedOrResumed = useCallback(
    (sid: string) => {
      setSubmissionId(sid);
      if (selfProj?.submission_id === sid && selfProj.state === "SUBMITTED") {
        setStep("status");
      } else {
        setStep("form");
      }
      void refreshSelfContext(selectedCommunityId, sid);
    },
    [refreshSelfContext, selectedCommunityId, selfProj],
  );

  const handleSubmitted = useCallback(
    (result: SourceSubmitResult) => {
      setSubmissionId(result.submission_id);
      setStep("status");
      void refreshSelfContext(selectedCommunityId, result.submission_id);
    },
    [refreshSelfContext, selectedCommunityId],
  );

  const handleStepBack = useCallback(() => {
    if (step === "status") {
      setStep("landing");
      return;
    }
    if (step === "form") {
      setStep("landing");
      return;
    }
    if (step === "landing") {
      setStep("home");
      return;
    }
    onBackHome?.();
  }, [onBackHome, step]);

  const steps: ReadonlyArray<{
    readonly id: OnboardingWorkspaceStep;
    readonly label: string;
  }> = [
    { id: "home", label: copy.stepHome },
    { id: "landing", label: copy.stepLanding },
    { id: "form", label: copy.stepForm },
    { id: "status", label: copy.stepStatus },
  ];

  return (
    <section data-s4r6=""
      className="stack-md dev27-workspace"
      data-testid="onboarding-workspace-view"
      aria-labelledby="onb-workspace-heading"
    >
      <header className="card dev27-editorial-card stack-sm">
        <div className="row-between">
          <div className="stack-xs">
            <h1
              id="onb-workspace-heading"
              data-route-heading="true"
              tabIndex={-1}
              style={{ margin: 0, fontSize: "1.25rem" }}
            >
              {copy.title}
            </h1>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>
          <button
            type="button"
            className="btn btn-secondary btn-back touch-target"
            data-testid="onb-ws-back-btn"
            onClick={handleStepBack}
          >
            <span aria-hidden="true">←</span>
            <span>{copy.backStepBtn}</span>
          </button>
        </div>

        <div className="dev27-control-row">
          <label htmlFor="onb-ws-community-select" className="field-label">
            {copy.communityLabel}
          </label>
          <select
            id="onb-ws-community-select"
            className="field-select"
            data-testid="onb-ws-community-select"
            value={selectedCommunityId}
            onChange={(ev) => {
              const nextComm = ev.target.value;
              setSelectedCommunityId(nextComm);
              setSubmissionId(null);
              if (step === "form") {
                setStep("landing");
              }
            }}
          >
            {COMMUNITY_OPTIONS.map((opt) => (
              <option key={opt.id} value={opt.id}>
                {locale === "ru" ? opt.labelRu : opt.labelEn}
              </option>
            ))}
          </select>
        </div>

        <div
          className="setup-tabs dev27-step-tabs"
          role="tablist"
          aria-label={copy.stepNavLabel}
          data-testid="onb-ws-steps"
        >
          {steps.map((item) => {
            const active = step === item.id;
            return (
              <button
                key={item.id}
                type="button"
                role="tab"
                id={`onb-ws-step-${item.id}`}
                aria-selected={active}
                className="btn btn-nav setup-tab touch-target"
                data-testid={`onb-ws-step-${item.id}`}
                onClick={() => setStep(item.id)}
              >
                {item.label}
              </button>
            );
          })}
        </div>
      </header>

      <div className="stack-md" style={{ minWidth: 0 }}>
        {step === "home" && (
          <CommunityHomeView
            initialCommunityId={selectedCommunityId}
            onNavigateForms={onNavigateForms}
            onNavigateSettings={onNavigateSettings}
            onNavigateOnboarding={(commId) => {
              if (commId && commId !== selectedCommunityId) {
                setSelectedCommunityId(commId);
              }
              setStep("landing");
            }}
          />
        )}

        {step === "landing" && (
          <OnboardingLandingView
            tenantId={tenantId}
            communityId={selectedCommunityId}
            onStartedOrResumed={handleStartedOrResumed}
            onBackToHome={() => setStep("home")}
          />
        )}

        {step === "form" &&
          (submissionId ? (
            <OnboardingFormView
              tenantId={tenantId}
              communityId={selectedCommunityId}
              submissionId={submissionId}
              onSubmitted={handleSubmitted}
              onSaved={() => {
                void refreshSelfContext(selectedCommunityId, submissionId);
              }}
              onBack={() => setStep("landing")}
            />
          ) : (
            <EmptyState
              title={copy.noSubmissionTitle}
              message={copy.noSubmissionBody}
              actionLabel={copy.gotoLandingBtn}
              actionTestId="onb-ws-goto-landing-btn"
              onAction={() => setStep("landing")}
            />
          ))}

        {step === "status" && (
          <OnboardingStatusView
            tenantId={tenantId}
            communityId={selectedCommunityId}
            submissionId={submissionId}
            onProjectionLoaded={handleProjectionLoaded}
            onStartOrResume={() => setStep("landing")}
            onBackToHome={() => setStep("home")}
            attributionSlot={
              <AttributionCaptureSummary
                attribution={selfProj?.attribution ?? null}
                choices={frozenChoices}
                state={selfProj?.state}
                locale={locale}
              />
            }
          />
        )}
      </div>
    </section>
  );
}

export default OnboardingWorkspaceView;

type JoinStatus = {
  state: AccessRequestState;
  reason: string | null;
  operation: string | null;
  observation: "PRESENT" | "ABSENT" | "UNKNOWN";
};
type PersonalSubmission = OnboardingSelfProjection & { join_status?: JoinStatus; source_controls?: SourceControls };

function JoinResult({ status, en }: { status?: JoinStatus; en: boolean }) {
  const state = status?.state;
  const result = state === "PENDING" ? (en ? "Awaiting review." : "Заявка на рассмотрении.")
    : state === "APPROVED" ? (en ? "Application approved." : "Заявка одобрена.")
    : state === "DECLINED" ? (en ? "Application declined." : "Заявка отклонена.")
    : state === "EXPIRED" ? (en ? "Application expired." : "Срок действия заявки истёк.")
    : state === "CANCELLED" ? (en ? "Application cancelled." : "Заявка отменена.")
    : null;
  if (!result || !status) return <p role="status">{en
    ? "Join request status unavailable." : "Статус заявки пока недоступен."}</p>;
  const operation = status.operation;
  const progress = operation === "QUEUED" ? (en ? "Queued" : "В очереди")
    : operation === "RUNNING" ? (en ? "In progress" : "Выполняется")
    : operation === "CONFIRMED" ? (en ? "Confirmed" : "Подтверждено")
    : operation === "FAILED" ? (en ? "Failed" : "Ошибка")
    : operation === "EXPIRED" ? (en ? "Expired" : "Срок истёк")
    : operation === "CANCELLED" ? (en ? "Cancelled" : "Отменено")
    : operation === "SUPERSEDED" ? (en ? "Superseded" : "Заменено")
    : (en ? "Unknown" : "Нет данных");
  return (
    <div role="status" style={{ overflowWrap: "anywhere" }}>
      <p><strong>{result}</strong></p>
      {state === "DECLINED" && typeof status.reason === "string" && status.reason.trim() &&
        <p>{en ? "Reason" : "Причина"} · {status.reason}</p>}
      {state === "DECLINED" && <p>{en ? "Contact community support to clarify the decision." :
        "Если нужны пояснения, обратитесь в поддержку сообщества."}</p>}
      {state === "PENDING" && <p>{en ? "Wait for review, then refresh the status." : "Дождитесь решения и обновите статус."}</p>}
      {state === "APPROVED" && <h3>{en ? "Telegram membership" : "Участие в Telegram"}</h3>}
      {operation && <p>{en ? "Processing" : "Исполнение решения"} · {progress}</p>}
      {state === "APPROVED" && <p>{status.observation === "PRESENT"
        ? (en ? "Telegram membership confirmed." : "Участие в Telegram подтверждено.")
        : status.observation === "ABSENT" ? (en ? "At the last check you were outside the group. Check your access in Community." :
          "При последней проверке вас не было в группе. Проверьте доступ в сообществе.")
        : (en ? "Telegram membership has not been confirmed." : "Участие в Telegram пока не подтверждено.")}</p>}
    </div>
  );
}

function SubmittedSource({ tenant, self, en }: {
  tenant: string; self: PersonalSubmission; en: boolean;
}) {
  const [label, setLabel] = useState("");
  const choice = self.answer?.choice_id;
  const { submission_id, form_id, form_version, attribution } = self;
  useEffect(() => {
    let live = true;
    if (submission_id && choice && form_id && form_version) {
      void readFrozenForm({ scope: { kind: "TENANT", tenant_id: tenant }, submission_id })
        .then(({ result }) => {
          if (!live || result.form_id !== form_id || result.version !== form_version) return;
          const matches = result.choices.filter(c => c.choice_id === choice);
          if (matches.length === 1) setLabel(matches[0].label);
        }).catch(() => { /* Status remains available without the historical form. */ });
    }
    return () => { live = false; };
  }, [tenant, submission_id, form_id, form_version, choice]);
  const observed = attribution?.observed_synthetic === false;
  return <section data-s4r6="" data-testid="submitted-source">
    <h2>{en ? "Acquisition source" : "Источник привлечения"}</h2>
    {label && <>
      <p>{en ? "Your answer" : "Ваш ответ"} · {label}</p>
      <small>{en ? "Form at submission" : "Анкета на момент отправки"} №{form_version}</small>
    </>}
    <p>{observed && attribution.observed_invite?.trim()
      ? (en ? "An invitation link was recorded." : "Зафиксирован переход по приглашению.")
      : (en ? "No invitation details available." : "Сведений о приглашении нет.")}</p>
    {observed && attribution.campaign_id?.trim() &&
      <p>{en ? "Campaign recorded." : "Зафиксирована кампания."}</p>}
  </section>;
}

function PersonalApplication({
  tenant,
  community,
}: {
  tenant: string;
  community: HomeReadResult;
}) {
  const home = useHome();
  const en = useI18n().locale === "en";
  const scope = { kind: "TENANT" as const, tenant_id: tenant };
  const community_id = community.community_id;
  const [self, setSelf] = useState<PersonalSubmission | null>(null);
  const [form, setForm] = useState<FormReadResult | null>(null);
  const [choice, choose] = useState("");
  const [other, describe] = useState("");
  const [accepted, accept] = useState(false);
  const [notice, notify] = useState("");
  const [error, fail] = useState(false);
  const [busy, wait] = useState(true);
  const live = useRef(false);
  const pending = useRef(false);

  async function run(action: () => Promise<void>) {
    if (pending.current || !live.current) return;
    pending.current = true;
    wait(true);
    notify("");
    fail(false);
    try {
      await action();
    } catch {
      setSelf(null);
      setForm(null);
      fail(true);
    } finally {
      pending.current = false;
      wait(false);
    }
  }

  async function read() {
    const { result } = await readOnboardingProjection({
      scope,
      community_id,
      view: "SELF",
    });
    if (result.view !== "SELF" || !result.self || result.editor) throw Error();
    return result.self;
  }
  useLayoutEffect(() => {
    live.current = true;
    let cancelled = false;
    queueMicrotask(() => {
      if (!cancelled) void run(async () => setSelf(await read()));
    });
    return () => {
      cancelled = true;
      live.current = false;
    };
  }, [tenant, community_id]);

  async function refreshStatus(id: string, version: number) {
    const current = await read();
    if (!live.current) return;
    if (current.state !== "SUBMITTED" || current.submission_id !== id ||
        !current.version || current.version < version) throw Error();
    setSelf(current);
  }

  const actions = community.actions ?? [];
  const resume =
    self?.state === "IN_PROGRESS" &&
    actions.includes("RESUME") &&
    community.onboarding?.submission_id === self.submission_id;
  const start =
    (self?.state === "NOT_STARTED" && actions.includes("START")) ||
    (self?.state === "EXPIRED" && actions.includes("REENTER"));
  async function open() {
    if (!self || (!resume && !start)) return;
    if (resume && (!self.version || !self.submission_id)) throw Error();
    const { result } = resume
      ? await resumeOnboarding({
          scope,
          community_id,
          expected_version: self.version!,
        })
      : await startOnboarding({ scope, community_id });
    if (!live.current) return;
    if (
      result.state !== "IN_PROGRESS" ||
      !result.submission_id ||
      (resume && result.submission_id !== self.submission_id)
    )
      throw Error();
    const current = await read();
    if (!live.current) return;
    if (
      current.state !== "IN_PROGRESS" ||
      current.submission_id !== result.submission_id ||
      !current.version ||
      current.version !== result.version ||
      !current.rules_version ||
      current.form_version !== result.form_version
    )
      throw Error();
    const frozen = (
      await readFrozenForm({ scope, submission_id: result.submission_id })
    ).result;
    if (
      frozen.form_id !== current.form_id ||
      frozen.version !== current.form_version ||
      !parseFormText(frozen.rules_text) ||
      !Array.isArray(frozen.choices)
    )
      throw Error();
    setSelf(current);
    setForm(frozen);
    choose(current.answer?.choice_id ?? "");
    describe(current.answer?.other_text ?? "");
    accept(current.accepted_rules === true);
  }

  const selected = form?.choices.find((c) => c.choice_id === choice);
  const text = selected?.kind === "OTHER" ? normalizeNfcTrim(other) : "";
  const invalid =
    Array.from(text).length > 120 || containsHtmlOrForbiddenControl(text);
  async function save(submit: boolean) {
    if (
      !form ||
      !self?.submission_id ||
      !self.version ||
      !self.rules_version ||
      !selected ||
      invalid
    )
      return;
    const input = {
      scope,
      submission_id: self.submission_id,
      expected_version: self.version,
      form_version: form.version,
      answer: { choice_id: selected.choice_id, other_text: text || null },
    };
    if (submit && !accepted) return;
    const { result } = submit
      ? await submitOnboardingSource({
          ...input,
          rules_version: self.rules_version,
          accepted_rules: true,
        })
      : await saveOnboardingDraft({ ...input, accepted_rules: accepted });
    if (!live.current) return;
    if (
      result.submission_id !== self.submission_id ||
      !(result.version > self.version) ||
      result.state !== (submit ? "SUBMITTED" : "IN_PROGRESS")
    )
      throw Error();
    setSelf({ ...self, version: result.version, state: result.state });
    if (submit) {
      setForm(null);
      // A failed status read must not invite a second submission.
      try { await refreshStatus(self.submission_id, result.version); }
      catch { if (live.current) setSelf({ ...self, state: "SUBMITTED", version: result.version, join_status: undefined }); }
    } else {
      const saved = await read();
      if (!live.current) return;
      if (saved.state !== "IN_PROGRESS" || saved.submission_id !== result.submission_id ||
          saved.version !== result.version || saved.form_id !== self.form_id ||
          saved.form_version !== form.version || saved.answer?.choice_id !== input.answer.choice_id ||
          (saved.answer.other_text ?? null) !== input.answer.other_text) throw Error();
      setSelf(saved);
      notify("saved");
    }
  }

  const content = form && parseFormText(form.rules_text);
  return (
    <section data-s4r6="" className="at-box">
      <h1>{en ? "My application" : "Моя анкета"}</h1>
      <p>{community.name}</p>
      {error ? (
        <div role="alert">
          <p>{en ? "Couldn’t check your application. Refresh the community details." : "Не удалось проверить анкету. Обновите данные сообщества."}</p>
          <button disabled={busy} onClick={() => void run(async () => {
            await home.refreshHome();
            if (live.current) setSelf(await read());
          })}>{en ? "Refresh" : "Обновить"}</button>
        </div>
      ) : content && form ? (
        <>
          <h2>{content.heading}</h2>
          <p>{content.intro}</p>
          <fieldset disabled={busy} className="at-application">
            <legend>{content.question}</legend>
            <small>{en ? "Required · choose one answer" : "Обязательный вопрос · один ответ"}</small>
            {form.choices.map((c) => (
              <label className="at-choice" key={c.choice_id}>
                <input
                  type="radio"
                  name="source" required
                  checked={choice === c.choice_id}
                  onChange={() => {
                    choose(c.choice_id);
                    notify("");
                  }}
                />
                {c.label}
              </label>
            ))}
            {selected?.kind === "OTHER" && (
              <label>
                {en ? "Tell us more" : "Уточните ответ"}
                <input
                  value={other}
                  onChange={(e) => {
                    describe(e.target.value);
                    notify("");
                  }}
                />
              </label>
            )}
            {invalid && (
              <p role="alert">{en ? "Use plain text, up to 120 characters." : "Введите обычный текст до 120 символов."}</p>
            )}
            <p style={{ whiteSpace: "pre-wrap" }}>{content.rules_body}</p>
            <label className="at-choice">
              <input
                type="checkbox"
                checked={accepted}
                onChange={(e) => {
                  accept(e.target.checked);
                  notify("");
                }}
              />
              {en ? "I accept the community rules" : "Принимаю правила сообщества"}
            </label>
          </fieldset>
          <button
            disabled={busy || invalid || !selected}
            onClick={() => void run(() => save(false))}
          >
            {en ? "Save draft" : "Сохранить черновик"}
          </button>
          <button
            disabled={busy || invalid || !selected || !accepted}
            onClick={() => void run(() => save(true))}
          >
            {en ? "Submit application" : "Отправить анкету"}
          </button>
          {notice && <p role="status">{en ? "Draft saved." : "Черновик сохранён."}</p>}
        </>
      ) : !self ? (
        <p role="status">{en ? "Checking your application…" : "Проверяем анкету…"}</p>
      ) : self.deletion_state === "DELETION_PENDING" || self.deletion_state === "DELETED" ? (
        <>
          <p role="status">{self.deletion_state === "DELETED" ? (en ? "Answer deleted." : "Ответ удалён.")
            : (en ? "Deletion requested. Answer hidden." : "Удаление запрошено. Ответ скрыт.")}</p>
          {self.source_controls && self.submission_id && <ApplicationSourceControls
            controls={{...self.source_controls, can_correct:false, can_delete:false, choices:[]}}
            id={self.submission_id} tenant={tenant} community={community_id} en={en} busy={busy} execute={() => {}} />}
          <button disabled={busy} onClick={() => void run(async () => setSelf(await read()))}>
            {en ? "Refresh status" : "Обновить статус"}</button>
        </>
      ) : self.state === "SUBMITTED" ? (
        <>
          <div className="r4-card">
          <h2>{en ? "Join request" : "Заявка на вступление"}</h2>
          {busy ? <p role="status">{en ? "Checking status…" : "Проверяем статус…"}</p>
            : <JoinResult status={self.join_status} en={en} />}
          <button disabled={busy} onClick={() => void run(async () => {
            if (!self.submission_id || !self.version) throw Error();
            await refreshStatus(self.submission_id, self.version);
          })}>{en ? "Refresh status" : "Обновить статус"}</button>
          </div>
          <details className="r4-section">
            <summary>{en ? "Application and source" : "Анкета и источник"}</summary>
          <p role="status">{en ? "Application submitted." : "Анкета отправлена."}</p>
          <SubmittedSource key={JSON.stringify([tenant, self.submission_id, self.version, self.form_id, self.form_version, self.answer?.choice_id])}
            tenant={tenant} self={self} en={en} />
          {self.source_controls && self.submission_id && self.version === self.source_controls.version &&
            <ApplicationSourceControls key={self.version} controls={self.source_controls}
              id={self.submission_id} tenant={tenant} community={community_id} en={en} busy={busy}
              execute={(mutate, deleting) => void run(async () => {
                setSelf(null);
                await mutate();
                const updated = await read();
                if (updated.submission_id !== self.submission_id || !updated.version ||
                    updated.version <= (self.version ?? 0) || (deleting &&
                    !["DELETED", "DELETION_PENDING"].includes(updated.deletion_state ?? ""))) throw Error();
                if (live.current) setSelf(updated);
              })} />}
          </details>
        </>
      ) : community.publication_state === "PUBLISHED" &&
        community.rules &&
        (start || resume) ? (
        <button disabled={busy} onClick={() => void run(open)}>
          {en ? (resume ? "Resume application" : "Start application") : (resume ? "Продолжить анкету" : "Начать анкету")}
        </button>
      ) : (
        <>
          <p>{en ? "Applications are currently unavailable." : "Сейчас заполнение анкеты недоступно."}</p>
          <button onClick={() => void home.refreshHome()}>{en ? "Refresh" : "Обновить"}</button>
        </>
      )}
    </section>
  );
}

type ApplicationRow = {
  id: string;
  own: boolean;
  submitted_at: string;
  form_version: number;
};
type ApplicationDecision = {
  request_id: string;
  version: number;
  state: AccessRequestState;
  can_decide: boolean;
  can_check_membership?: boolean;
  reason: string | null;
  history: { seq: number; state: AccessRequestState; reason: string; at: string; override: boolean }[];
};

type ApplicationCard = ApplicationRow & {
  source_controls?: SourceControls;
  acquisition?: {
    category: "telegram_channel" | "member_referral" | "youtube" | "partner" | null;
    conflict?: boolean;
    invite: boolean;
    campaign: boolean;
    reported: boolean;
  };
  decision?: ApplicationDecision;
  rules_version: number;
  accepted_rules: boolean;
  answer?: { question: string; label: string; other: string | null };
};

function AcquisitionSource({ card, en }: { card: ApplicationCard; en: boolean }) {
  const source = card.acquisition;
  const category = source?.category && {
    telegram_channel: en ? "Telegram channel" : "Канал Telegram",
    member_referral: en ? "Member referral" : "Рекомендация участника",
    youtube: "YouTube",
    partner: en ? "Partners" : "Партнёры",
  }[source.category];
  const hasRoute = source?.invite === true || source?.campaign === true || !!category;
  return (
    <section data-s4r6="">
      {source && <>
        <h4>{en ? "How the applicant arrived" : "Как заявитель перешёл в сообщество"}</h4>
        {hasRoute ? (
          <ul>
            {source.invite && <li>{en ? "Invite link recorded" : "Зафиксирован переход по приглашению"}</li>}
            {source.campaign && <li>{en ? "Campaign matched automatically" : "Система определила кампанию"}</li>}
            {category && <li>{en ? "Detected source" : "Источник по данным системы"} · {category}</li>}
          </ul>
        ) : <p>{en ? "The system could not identify the entry link."
          : "Система не определила, по какой ссылке пришёл заявитель."}</p>}
      </>}
      <h4>{en ? "Applicant’s answer on the form" : "Ответ заявителя в анкете"}</h4>
      {card.answer ? (
        <>
          <p>{card.answer.question}</p>
          <p><strong>{card.answer.label}</strong></p>
          {card.answer.other && <p>{card.answer.other}</p>}
        </>
      ) : <p>{en ? "Answer unavailable." : "Ответ недоступен."}</p>}
      {source?.conflict === true && source.reported === true && card.answer && (
        <p>{en ? "The recorded source differs from the applicant’s answer."
          : "Источник по данным системы отличается от ответа заявителя."}</p>
      )}
    </section>
  );
}

function ApplicationReview({ tenant, community, en }: {
  tenant: string;
  community: string;
  en: boolean;
}) {
  const canListOthers = useHome().hasPermittedAction("access.read");
  const [query, search] = useState("");
  const [items, list] = useState<ApplicationRow[]>();
  const [card, show] = useState<ApplicationCard>();
  const [publishedVersion, setPublishedVersion] = useState<number | null>(null);
  const [busy, wait] = useState(false);
  const [failed, fail] = useState(false);
  const sequence = useRef(0);
  const writing = useRef(false);
  const [uncertain, warn] = useState(false);
  useLayoutEffect(() => () => { sequence.current++; }, []);

  const canDecide = card?.own === false && card.decision?.can_decide === true;

  async function decide(decision: AccessDecision, reason: string) {
    const target = card?.decision;
    if (!card || !canDecide || target?.state !== "PENDING" || busy || writing.current) return;
    writing.current = true;
    wait(true);
    const request = ++sequence.current;
    let confirmed = false;
    try {
      const { result } = await decideAccessRequest({
        tenantId: tenant, requestId: target.request_id, expectedVersion: target.version,
        decision, reason,
      });
      confirmed = result.request_id === target.request_id && result.decision === decision &&
        result.version === target.version + 1 && !!result.operation_id;
    } catch {
      // Re-read the authoritative card even on a timeout. Never replay the mutation automatically.
    } finally {
      writing.current = false;
      if (request === sequence.current) await load(card.id, !confirmed);
    }
  }

  async function load(id?: string, unconfirmed = false) {
    warn(unconfirmed);
    const request = ++sequence.current;
    wait(true);
    fail(false);
    show(undefined);
    list(undefined);
    try {
      const { result } = await readOnboardingProjection({
        scope: { kind: "TENANT", tenant_id: tenant },
        community_id: community,
        view: "EDITOR",
        submission_id: id,
      });
      if (request !== sequence.current) return;
      const editor = result.editor as (typeof result.editor & {
        applications?: { items: ApplicationRow[]; card: ApplicationCard | null };
      });
      const data = editor?.applications;
      if (result.view !== "EDITOR" || result.self || editor?.community_id !== community ||
          !editor.capabilities.can_publish || !data || !Array.isArray(data.items)) throw Error();
      if (id) {
        if (data.card?.id !== id) throw Error();
        setPublishedVersion(editor.current_published_version);
        show(data.card);
      } else {
        if (data.card || data.items.some(item => !item.id || !item.form_version ||
          !Number.isFinite(Date.parse(item.submitted_at)))) throw Error();
        list(data.items);
      }
    } catch {
      if (request === sequence.current) fail(true);
    } finally {
      if (request === sequence.current) wait(false);
    }
  }

  function title(row: ApplicationRow) {
    const date = new Date(row.submitted_at).toLocaleString(en ? "en-GB" : "ru-RU");
    const name = row.own ? (en ? "My application" : "Моя анкета") : (en ? "Application" : "Анкета");
    return name + " · v" + row.form_version + " · " + date;
  }

  const matches = items?.filter(row => title(row).toLowerCase().includes(query.toLowerCase().trim()));
  return (
    <section data-s4r6="" className="at-box s4-panel" aria-busy={busy}>
      <h2>{canListOthers ? (en ? "Submitted applications" : "Отправленные анкеты")
        : (en ? "Your submissions" : "Мои отправленные анкеты")}</h2>
      {!canListOthers && <p className="text-sm">{en
        ? "Only your own applications are visible. Reviewing other members requires access to the project queue."
        : "Здесь видны только ваши анкеты. Чтобы рассматривать заявки других участников, нужен доступ к очереди проекта."}</p>}
      <button disabled={busy} onClick={() => void load()}>
        {card ? (en ? "Back to queue" : "К очереди") :
          items || failed ? (en ? "Refresh queue" : "Обновить очередь") :
          canListOthers ? (en ? "Open queue" : "Открыть очередь") : (en ? "Show my applications" : "Показать мои анкеты")}
      </button>
      {busy && <p role="status">{en ? "Loading…" : "Загрузка…"}</p>}
      {uncertain && !busy && <p role="alert">{en
        ? "Decision not confirmed. Check the current status before trying again."
        : "Решение не подтверждено. Перед повтором проверьте текущий статус."}</p>}
      {failed && <p role="alert">{en ? "Applications unavailable. Refresh the queue." :
        "Анкеты недоступны. Обновите очередь."}</p>}
      {items && !items.length && <p>{en ? "No submissions visible to you." : "Нет доступных вам анкет."}</p>}
      {!!items?.length && <div className="s4-controls">
        <input type="search" autoComplete="off" value={query} onChange={e => search(e.target.value)}
          aria-label={en ? "Find submissions" : "Поиск анкет"} placeholder={en ? "Date or version" : "Дата или версия"} />
        <small role="status">{en ? "Found" : "Найдено"} · {matches?.length}</small>
      </div>}
      {!!items?.length && !matches?.length && <button type="button" onClick={() => search("")}>
        {en ? "No matches · clear search" : "Нет совпадений · очистить поиск"}</button>}
      <div className="s4r6-list r6-list">{matches?.map(row => (
        <button type="button" className="s4r6-link r6-row" key={row.id} onClick={() => void load(row.id)}>
          {title(row)}
        </button>
      ))}</div>
      {card && <article style={{ overflowWrap: "anywhere" }}>
        <h3>{title(card)}</h3>
        {card.answer && publishedVersion != null && publishedVersion > card.form_version && (
          <p className="text-sm text-muted">
            {en ? `The question and option label are from v${card.form_version}. The current form is v${publishedVersion}.`
              : `Вопрос и название варианта показаны по анкете v${card.form_version}. Сейчас опубликована v${publishedVersion}.`}
          </p>
        )}
        <p>{en ? "Submitted" : "Отправлена"} · {en ? "Rules" : "Правила"} v{card.rules_version}
          {card.accepted_rules && (en ? " · Accepted" : " · Приняты")}</p>
        <AcquisitionSource card={card} en={en} />
        {card.source_controls && <ApplicationSourceControls controls={card.source_controls}
          tenant={tenant} community={community} id={card.id} en={en} busy={busy}
          execute={async (mutate, deleting) => {
            if (writing.current || busy) return;
            writing.current = true;
            const token = ++sequence.current;
            wait(true);
            show(undefined);
            try {
              await mutate();
              if (token === sequence.current) await load(deleting ? undefined : card.id);
            } catch {
              if (token === sequence.current) { fail(true); wait(false); }
            } finally { writing.current = false; }
          }} />}
        {card.decision ? (
          <DecisionPanel data={card.decision} own={card.own === true} canDecide={canDecide} en={en} busy={busy} decide={decide} />
        ) : <p>{en ? "No accessible decision record." : "Нет доступной записи о решении."}</p>}
        {card.decision?.state === "APPROVED" && card.decision.can_check_membership === true && (
          <MembershipCheck key={JSON.stringify([card.id, card.decision.request_id, card.decision.version])}
            project_id={tenant} submission_id={card.id} version={card.decision.version} en={en} busy={busy} />
        )}
      </article>}
    </section>
  );
}

function DecisionPanel({ data, own, canDecide, en, busy, decide }: {
  own: boolean;
  canDecide: boolean;
  data: ApplicationDecision;
  en: boolean;
  busy: boolean;
  decide: (action: AccessDecision, reason: string) => Promise<void>;
}) {
  const [reason, edit] = useState("");
  const clean = reason.trim();
  const invalid = Array.from(clean).length > 2048 || containsHtmlOrForbiddenControl(reason);
  const status = (state: AccessRequestState) => ({
    PENDING: en ? "Pending" : "Ожидает решения",
    APPROVED: en ? "Approved" : "Одобрено",
    DECLINED: en ? "Declined" : "Отклонено",
    CANCELLED: en ? "Cancelled" : "Отменено",
    EXPIRED: en ? "Expired" : "Срок истёк",
  })[state];
  const explain = (text: string) => !en && text === "Approved by reviewer" ? "Одобрено проверяющим" : text;
  return (
    <section data-s4r6="">
      <h4>{en ? "Decision" : "Решение"}</h4>
      <p role="status">{status(data.state)}</p>
      {data.state === "PENDING" && (canDecide ? (
        <fieldset disabled={busy} style={{ minWidth: 0 }}>
          <legend>{en ? "Review application" : "Рассмотреть анкету"}</legend>
          <label>{en ? "Reason (required to decline)" : "Причина (обязательна для отклонения)"}
            <textarea rows={3} style={{ width: "100%", boxSizing: "border-box" }}
              value={reason} onChange={e => edit(e.target.value)} />
          </label>
          {invalid && <p role="alert">{en ? "Use plain text up to 2,048 characters."
            : "Введите обычный текст до 2048 символов."}</p>}
          <button type="button" disabled={invalid} onClick={() => void decide("APPROVE", clean)}>
            {en ? "Approve" : "Одобрить"}
          </button>
          <button type="button" disabled={invalid || !clean} onClick={() => void decide("DECLINE", clean)}>
            {en ? "Decline" : "Отклонить"}
          </button>
        </fieldset>
      ) : <p>{own
        ? (en ? "Another reviewer must decide on your application." : "Вашу заявку должен рассмотреть другой проверяющий.")
        : (en ? "You can view this request only." : "Вам доступен только просмотр заявки.")}</p>)}
      <h4>{en ? "Decision history" : "История решений"}</h4>
      {data.history.length ? (
        <ol className="s4r6-list">
          {data.history.map(event => (
            <li key={event.seq}>
              <time dateTime={event.at}>{new Date(event.at).toLocaleString(en ? "en-GB" : "ru-RU")}</time>
              {" · "}{event.override && (en ? "Revised decision · " : "Пересмотр · ")}{status(event.state)}
              <p style={{ whiteSpace: "pre-wrap" }}>{explain(event.reason)}</p>
            </li>
          ))}
        </ol>
      ) : <p>{data.reason ? explain(data.reason) : en ? "No decisions yet." : "Решений пока нет."}</p>}
    </section>
  );
}
