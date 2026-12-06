import { useCallback, useEffect, useState } from "react";
import { readFrozenForm, readOnboardingProjection } from "../api/onboarding";
import type {
  FormChoiceView,
  OnboardingSelfProjection,
  SourceSubmitResult,
} from "../api/types";
import { useI18n, type Locale } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { AttributionCaptureSummary } from "../components/AttributionCaptureSummary";
import { EmptyState } from "../components/StateViews";
import { CommunityHomeView } from "./CommunityHomeView";
import { OnboardingLandingView } from "./OnboardingLandingView";
import { OnboardingFormView } from "./OnboardingFormView";
import { OnboardingStatusView } from "./OnboardingStatusView";

export type OnboardingWorkspaceStep = "home" | "landing" | "form" | "status";

export interface OnboardingWorkspaceViewProps {
  readonly initialStep?: OnboardingWorkspaceStep;
  readonly initialCommunityId?: string;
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
export function OnboardingWorkspaceView({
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
  const [selfProj, setSelfProj] = useState<OnboardingSelfProjection | null>(null);
  const [frozenChoices, setFrozenChoices] = useState<readonly FormChoiceView[]>([]);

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
    <section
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
