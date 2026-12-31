import { Atlas } from "./components/Atlas";
import { R7Trail } from "./components/R3Space";
import { useRoutePosition } from "./state/useRoutePosition";
import { localBack, useLocalNavigation } from "./state/useLocalNavigation";
import { FormExitContext, type FormExit } from "./state/formExit";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { normalizeLocale, useI18n } from "./i18n";
import { setTelegramBackButton } from "./bridge/telegram";
import { SessionProvider, useSession } from "./state/sessionContext";
import { PreparedRulesProvider } from "./state/preparedRules";
import { HomeProvider, useHome } from "./state/homeContext";
import {
  PreferencesProvider,
  type PreferencesScopeSelector,
} from "./state/preferencesContext";
import { LiveAnnouncerProvider, useLiveAnnouncer } from "./components/LiveAnnouncer";
import { focusHeadingOrMain } from "./a11y/focus";
import { AppShell } from "./components/AppShell";
import { EntryGate } from "./screens/EntryGate";
import { BootstrapIdentityView } from "./screens/BootstrapIdentityView";
import { SetupView } from "./screens/SetupView";
import { TeamView } from "./screens/TeamView";
import { DiagnosticsView } from "./screens/DiagnosticsView";
import { AnalyticsView } from "./screens/AnalyticsView";
import { EntryControlView } from "./screens/EntryControlView";
import { ProjectEntryControl } from "./screens/ProjectEntryControl";
import { DecisionQueueView } from "./screens/DecisionQueueView";
import { SpacesView } from "./screens/SpacesView";
import { MigrationView } from "./screens/MigrationView";
import { ModerationHub } from "./screens/ModerationHub";
import { ModerationView } from "./screens/ModerationView";
import { RulesView } from "./screens/RulesView";
import { ProtectionView } from "./screens/ProtectionView";
import { SupportView } from "./screens/SupportView";
import { ProfileView } from "./screens/ProfileView";
import { PlansView } from "./screens/PlansView";
import { FormConfigView } from "./screens/FormConfigView";
import { OnboardingWorkspaceView } from "./screens/OnboardingWorkspaceView";
import { ExternalReentryView } from "./screens/ExternalReentryView";
import { SettingsView } from "./screens/SettingsView";
import { UnavailableView, UnknownRouteView } from "./screens/UnavailableView";
import { OwnerHome } from "./screens/OwnerHome";
import { AdminHome } from "./screens/AdminHome";
import { ModeratorHome } from "./screens/ModeratorHome";
import { MemberApplicantHome } from "./screens/MemberApplicantHome";
import {
  getCurrentRoute,
  isHomeRoute,
  navigateToRoute,
  routeHistoryDepth,
  parseRoutePath,
  roleToRoute,
  routeToPath,
  sanitizeFeatureSlug,
  type AppRoute,
} from "./router";
import type { HomeProjectSummary } from "./api/types";

export interface RoleHomeScreenProps {
  onNavigateFeature: (feature: string) => void;
  onNavigateReentry: () => void;
  onNavigateSettings: () => void;
  onNavigateEntry: () => void;
  onNavigateSetup?: () => void;
  onNavigateTeam?: () => void;
  onNavigateDiagnostics?: () => void;
  onNavigateCommunity?: () => void;
  onNavigateForms?: () => void;
  onNavigateOnboarding?: () => void;
  onNavigateAnalytics?: () => void;
  onNavigateEntryControl?: () => void;
  onNavigateQueue?: () => void;
  onNavigateSpaces?: () => void;
  onNavigateMigration?: () => void;
  onNavigateModeration?: () => void;
  onNavigateRules?: () => void;
  onNavigateProtection?: () => void;
  onNavigateSupport?: () => void;
  onNavigateProfile?: () => void;
  onNavigatePlans?: () => void;
}

export interface MemberApplicantHomeProps extends RoleHomeScreenProps {
  mode: "member" | "applicant";
}

function resolvePostAuthRoute(hint?: string): AppRoute | null {
  if (!hint || !hint.trim()) {
    return null;
  }
  const trimmed = hint.trim();
  if (trimmed.startsWith("/")) {
    const parsed = parseRoutePath(trimmed);
    return parsed.kind === "unknown" ? null : parsed;
  }
  const lowered = trimmed.toLowerCase();
  if (
    lowered === "owner" ||
    lowered === "owner_with_diag"
  ) {
    return { kind: "owner" };
  }
  if (lowered === "admin" || lowered === "analytics_only_admin") {
    return { kind: "admin" };
  }
  if (lowered === "moderator") {
    return { kind: "moderator" };
  }
  if (lowered === "member" || lowered === "privacy_agent") {
    return { kind: "member" };
  }
  if (lowered === "applicant" || lowered === "visitor") {
    return { kind: "applicant" };
  }
  return roleToRoute(trimmed, true);
}

interface RoutedAppProps {
  route: AppRoute;
  historyDepth: number;
  goTo: (next: AppRoute, options?: { replace?: boolean }) => void;
  goBack: (fallback: AppRoute) => void;
}

function AppRouterView({ route, historyDepth, goTo, goBack }: RoutedAppProps) {
  const { locale, t } = useI18n();
  const { announce } = useLiveAnnouncer();
  const session = useSession();
  const home = useHome();

  const pendingPostLoginRedirectRef = useRef<boolean>(false);
  const hasMountedRef = useRef<boolean>(false);
  const [workspaceCommunityId, setWorkspaceCommunityId] = useState<string | undefined>(
    undefined,
  );

  const resolveHomeRoute = useCallback((): AppRoute => {
    if (!session.authenticated) {
      return { kind: "applicant" };
    }
    const role =
      home.activeProject?.presentation_role ??
      home.homeContext?.projects[0]?.presentation_role ??
      null;
    return roleToRoute(role, true);
  }, [home.activeProject, home.homeContext, session.authenticated]);

  // Complete deferred post-login navigation once server homeContext resolves.
  useEffect(() => {
    if (!pendingPostLoginRedirectRef.current) {
      return;
    }
    if (!session.authenticated) {
      pendingPostLoginRedirectRef.current = false;
      return;
    }
    if (home.viewState === "READY" || home.viewState === "EMPTY") {
      pendingPostLoginRedirectRef.current = false;
      goTo(resolveHomeRoute());
    }
  }, [goTo, home.viewState, resolveHomeRoute, session.authenticated]);

  // Recover authoritative server home capabilities when connectivity returns after OFFLINE_LIMITED.
  useEffect(() => {
    if (
      session.authenticated &&
      !home.isOffline &&
      home.viewState === "OFFLINE_LIMITED"
    ) {
      void home.refreshHome();
    }
  }, [home.isOffline, home.refreshHome, home.viewState, session.authenticated]);

  // Move focus cleanly to main landmark after route transitions (never on first paint).
  const routeKey = routeToPath(route);
  useRoutePosition(routeKey, historyDepth, session.operatorUI ? session.sessionKey : null);
  useEffect(() => {
    if (!hasMountedRef.current) {
      hasMountedRef.current = true;
      return;
    }
    focusHeadingOrMain("main-content");
  }, [routeKey]);

  const rootTab = session.operatorUI &&
    (route.kind === "projects" || route.kind === "profile" || route.kind === "support");
  const atRoot = route.kind === "entry" || (session.operatorUI &&
    (isHomeRoute(route) || route.kind === "platform" || (rootTab && historyDepth === 0)));
  const nested = useLocalNavigation(routeKey, session.operatorUI ? session.sessionKey : null);
  const canGoBack = nested || (!atRoot && (historyDepth > 0 || !isHomeRoute(route)));

  const handleBack = useCallback(() => {
    // A native Back press must not navigate away beneath a modal.
    const dialog = Array.from(document.querySelectorAll('dialog[open], [role="dialog"][aria-modal="true"]')).pop();
    if (dialog) {
      if (dialog instanceof HTMLDialogElement) {
        if (dialog.dispatchEvent(new Event("cancel", { cancelable: true }))) dialog.close();
      } else {
        document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
      }
      return;
    }
    const back = localBack();
    if (back) back.click();
    else goBack(resolveHomeRoute());
  }, [goBack, resolveHomeRoute]);

  // Keep Telegram WebApp native BackButton synced with shell back navigation.
  useEffect(() => {
    return setTelegramBackButton(canGoBack, handleBack);
  }, [canGoBack, handleBack]);

  const handleGoHome = useCallback(() => {
    if (!session.authenticated && route.kind === "entry") {
      goTo({ kind: "applicant" });
      return;
    }
    goTo(resolveHomeRoute());
  }, [goTo, resolveHomeRoute, route.kind, session.authenticated]);

  const handleGoSettings = useCallback(() => {
    goTo({ kind: "settings" });
  }, [goTo]);

  const handleGoEntry = useCallback(() => {
    goTo({ kind: "entry" });
  }, [goTo]);

  const handleGoBootstrap = useCallback(() => {
    goTo({ kind: "bootstrap" });
  }, [goTo]);

  const handleGoSetup = useCallback(() => {
    goTo({ kind: "setup" });
  }, [goTo]);

  const handleGoTeam = useCallback(() => {
    goTo({ kind: "team" });
  }, [goTo]);

  const handleGoDiagnostics = useCallback(() => {
    goTo({ kind: "diagnostics" });
  }, [goTo]);

  const handleGoCommunity = useCallback(() => {
    goTo({ kind: "community" });
  }, [goTo]);

  const handleGoForms = useCallback(() => {
    goTo({ kind: "forms" });
  }, [goTo]);

  const handleGoOnboarding = useCallback(() => {
    goTo({ kind: "onboarding" });
  }, [goTo]);

  const handleGoAnalytics = useCallback(() => {
    goTo({ kind: "analytics" });
  }, [goTo]);

  const handleGoEntryControl = useCallback(() => {
    goTo({ kind: "entryControl" });
  }, [goTo]);

  const handleGoQueue = useCallback(() => {
    goTo({ kind: "queue" });
  }, [goTo]);

  const handleGoSpaces = useCallback(() => {
    goTo({ kind: "spaces" });
  }, [goTo]);

  const handleGoMigration = useCallback(() => {
    goTo({ kind: "migration" });
  }, [goTo]);

  const handleGoModeration = useCallback(() => {
    goTo({ kind: "moderation" });
  }, [goTo]);

  const handleGoRules = useCallback(() => {
    goTo({ kind: "rules" });
  }, [goTo]);

  const handleGoProtection = useCallback(() => {
    goTo({ kind: "protection" });
  }, [goTo]);

  const handleGoSupport = useCallback(() => {
    goTo({ kind: "support" });
  }, [goTo]);

  const handleGoProfile = useCallback(() => {
    goTo({ kind: "profile" });
  }, [goTo]);

  const handleGoPlans = useCallback(() => {
    goTo({ kind: "plans" });
  }, [goTo]);

  const handleGoReentry = useCallback(() => {
    goTo({ kind: "reentry" });
  }, [goTo]);

  const handleGoFeature = useCallback(
    (feature: string) => {
      const slug = sanitizeFeatureSlug(feature);
      if (slug === "project_setup") {
        goTo({ kind: "setup" });
        return;
      }
      if (slug === "team_management") {
        goTo({ kind: "team" });
        return;
      }
      if (slug === "diagnostics") {
        goTo({ kind: "diagnostics" });
        return;
      }
      if (slug === "onboarding_forms") {
        goTo({ kind: "forms" });
        return;
      }
      if (slug === "analytics" || slug === "traffic_sources") {
        goTo({ kind: "analytics" });
        return;
      }
      if (slug === "entry_control" || slug === "entry_policy") {
        goTo({ kind: "entryControl" });
        return;
      }
      if (slug === "queue" || slug === "decision_queue" || slug === "access_queue") {
        goTo({ kind: "queue" });
        return;
      }
      if (slug === "spaces" || slug === "community_spaces" || slug === "initial_spaces") {
        goTo({ kind: "spaces" });
        return;
      }
      if (slug === "migration" || slug === "member_migration" || slug === "entry_migration") {
        goTo({ kind: "migration" });
        return;
      }
      if (slug === "moderation" || slug === "manual_moderation" || slug === "moderation_signals") {
        goTo({ kind: "moderation" });
        return;
      }
      if (slug === "rules" || slug === "rule_editor" || slug === "rulespec") {
        goTo({ kind: "rules" });
        return;
      }
      if (slug === "protection" || slug === "detectors" || slug === "anti_flood") {
        goTo({ kind: "protection" });
        return;
      }
      if (slug === "support" || slug === "tickets" || slug === "appeals" || slug === "support_portal") {
        goTo({ kind: "support", project: true });
        return;
      }
      if (slug === "profile" || slug === "handles" || slug === "profile_privacy") {
        goTo({ kind: "profile" });
        return;
      }
      if (slug === "plans" || slug === "entitlements" || slug === "quotas" || slug === "plan_limits") {
        goTo({ kind: "plans" });
        return;
      }
      goTo({ kind: "unavailable", feature: slug });
    },
    [goTo],
  );

  const handleAuthenticated = useCallback(
    (defaultRoute?: string) => {
      const explicit = resolvePostAuthRoute(defaultRoute);
      if (explicit) {
        pendingPostLoginRedirectRef.current = false;
        goTo(explicit);
      } else {
        pendingPostLoginRedirectRef.current = true;
      }
      announce(t.entry.sessionActiveTitle, "polite");
    },
    [announce, goTo, t.entry.sessionActiveTitle],
  );

  const handleContinueVisitor = useCallback(() => {
    pendingPostLoginRedirectRef.current = false;
    goTo({ kind: "applicant" });
  }, [goTo]);

  const handleLogout = useCallback(() => {
    pendingPostLoginRedirectRef.current = false;
    void (async () => {
      await session.revokeSession();
      home.clearHomeCache();
      goTo({ kind: "entry" }, { replace: true });
    })();
  }, [goTo, home, session]);

  const handleProjectSelected = useCallback(
    (project: HomeProjectSummary) => {
      if (isHomeRoute(route)) {
        goTo(roleToRoute(project.presentation_role, session.authenticated));
      }
    },
    [goTo, route, session.authenticated],
  );

  const handleNavigatePath = useCallback(
    (rawPath: string) => {
      const parsed = parseRoutePath(rawPath);
      goTo(parsed);
    },
    [goTo],
  );

  const handleAuthorityRefresh = useCallback(async () => {
    await session.readSession();
    await home.refreshHome();
  }, [home, session]);

  const resolvedTenantId =
    home.activeProjectId ??
    home.homeContext?.active_project_id ??
    session.defaultTenantId ??
    (session.operatorUI ? "" : "proj-alpha");
  const resolvedCommunityId =
    home.activeCommunityId ??
    home.activeProject?.community_id ??
    home.homeContext?.active_community_id ??
    session.defaultCommunityId ??
    (session.operatorUI ? "" : "comm-alpha");

  const canViewAnalytics =
    home.hasPermittedAction("source.aggregate.read") ||
    home.hasPermittedAction("CR-05.analytics.read.v1");

  const canViewEntryControl =
    home.hasPermittedAction("entry.manage") ||
    home.hasPermittedAction("moderation.restrict") ||
    home.hasPermittedAction("operation.read");

  // The queue projection and list both require access.read. A grant to
  // decide an individual request does not authorize reading the whole queue.
  const canViewQueue = session.operatorUI ? home.hasPermittedAction("access.read") :
    home.hasPermittedAction("access.read") ||
    home.hasPermittedAction("request.decide") ||
    home.hasPermittedAction("request.override") ||
    home.hasPermittedAction("CR-06.access.list.v1") ||
    home.hasPermittedAction("CR-07.request.decide.v1");

  const permittedActionIds = useMemo(
    () => home.permittedActions.map((action) => action.command_id),
    [home.permittedActions],
  );

  const migrationPermitted =
    permittedActionIds.includes("migration.read") ||
    permittedActionIds.includes("migration.manage");

  // The moderation projection requires its own read capability. A scoped
  // restriction action on an entry episode does not authorize the dashboard.
  const moderationPermitted = home.hasPermittedAction("moderation.read") ||
    (session.operatorUI && (home.hasPermittedAction("team.read") || home.hasPermittedAction("moderation.restrict"))) ||
    (!session.operatorUI && (home.hasPermittedAction("moderation.signals.read") ||
      home.hasPermittedAction("moderation.restrict")));

  const rulesPermitted =
    home.hasPermittedAction("rule.read") ||
    home.hasPermittedAction("rule.preview") ||
    home.hasPermittedAction("rule.draft") ||
    home.hasPermittedAction("rule.publish");

  const protectionPermitted =
    home.hasPermittedAction("detectors.read") ||
    home.hasPermittedAction("detectors.evaluate") ||
    home.hasPermittedAction("detectors.review") ||
    home.hasPermittedAction("detectors.policy.manage") ||
    home.hasPermittedAction("detectors.protection.manage") ||
    home.hasPermittedAction("CR-18.detectors.projection.v1");

  const supportPermitted =
    home.hasPermittedAction("portal.read") ||
    home.hasPermittedAction("portal.support.read") ||
    home.hasPermittedAction("portal.support.self") ||
    home.hasPermittedAction("portal.support.team") ||
    home.hasPermittedAction("portal.support.appeal") ||
    home.hasPermittedAction("portal.op.read") ||
    home.hasPermittedAction("CR-19.portal.projection.v1") ||
    home.hasPermittedAction("CR-11.ticket.list.v1") ||
    home.hasPermittedAction("CR-11.ticket.create.v1") ||
    home.hasPermittedAction("CR-11.appeal.review.v1");

  const profilePermitted =
    home.hasPermittedAction("portal.read") ||
    home.hasPermittedAction("portal.profile.self") ||
    home.hasPermittedAction("portal.profile.visible") ||
    home.hasPermittedAction("portal.handle.self") ||
    home.hasPermittedAction("portal.handle.reissue") ||
    home.hasPermittedAction("CR-19.portal.projection.v1") ||
    home.hasPermittedAction("CR-15.profile.read.v1") ||
    home.hasPermittedAction("CR-15.profile.create.v1") ||
    home.hasPermittedAction("CR-16.handle.availability.v1");

  const plansPermitted =
    home.hasPermittedAction("portal.read") ||
    home.hasPermittedAction("portal.plan.read") ||
    home.hasPermittedAction("portal.plan.manage") ||
    home.hasPermittedAction("CR-19.portal.projection.v1") ||
    home.hasPermittedAction("CR-03.entitlements.read.v1");

  const sharedRoleProps: RoleHomeScreenProps = {
    onNavigateFeature: handleGoFeature,
    onNavigateReentry: handleGoReentry,
    onNavigateSettings: handleGoSettings,
    onNavigateEntry: handleGoEntry,
    onNavigateSetup: handleGoSetup,
    onNavigateTeam: handleGoTeam,
    onNavigateDiagnostics: handleGoDiagnostics,
    onNavigateCommunity: handleGoCommunity,
    onNavigateForms: handleGoForms,
    onNavigateOnboarding: handleGoOnboarding,
    onNavigateAnalytics: handleGoAnalytics,
    onNavigateEntryControl: handleGoEntryControl,
    onNavigateQueue: handleGoQueue,
    onNavigateSpaces: handleGoSpaces,
    onNavigateMigration: handleGoMigration,
    onNavigateModeration: handleGoModeration,
    onNavigateRules: handleGoRules,
    onNavigateProtection: handleGoProtection,
    onNavigateSupport: handleGoSupport,
    onNavigateProfile: handleGoProfile,
    onNavigatePlans: handleGoPlans,
  };

  let screen: ReactNode;
  switch (route.kind) {
    case "workspace":
      if (session.operatorUI) {
        switch (home.activeProject?.presentation_role) {
          case "OWNER": screen = <OwnerHome {...sharedRoleProps} />; break;
          case "ADMIN": screen = <AdminHome {...sharedRoleProps} />; break;
          case "MODERATOR": screen = <ModeratorHome {...sharedRoleProps} />; break;
          case "MEMBER": screen = <MemberApplicantHome {...sharedRoleProps} mode="member" />; break;
          case "APPLICANT": screen = <MemberApplicantHome {...sharedRoleProps} mode="applicant" />; break;
        }
        break;
      }
      screen = <EntryGate onAuthenticated={handleAuthenticated} />;
      break;
    case "platform": case "projects": case "create":
    case "entry":
      screen = (
        <EntryGate
          onAuthenticated={handleAuthenticated}
          onContinueVisitor={handleContinueVisitor}
          onOpenBootstrap={handleGoBootstrap}
        />
      );
      break;
    case "bootstrap":
      screen = (
        <BootstrapIdentityView
          onProjectActivated={async (projectId) => {
            await session.readSession();
            await home.selectProject(projectId);
            await home.refreshHome();
          }}
          onNavigateSetup={handleGoSetup}
          onBackEntry={handleGoEntry}
        />
      );
      break;
    case "setup":
      screen = (
        <SetupView
          key={JSON.stringify([resolvedTenantId, resolvedCommunityId, route.links])}
          initialTab={route.links && session.operatorUI && home.viewState === "READY" &&
            home.activeProject?.presentation_role === "OWNER" &&
            home.activeProject.state === "ACTIVE" && resolvedTenantId.startsWith("ft-project-")
            ? "links" : "projects"}
          onOpenRules={rulesPermitted && session.sessionKey ? (id) => {
            if (!id || !session.sessionKey || !resolvedTenantId || !resolvedCommunityId) return;
            goTo({ kind: "rules", fromBot: {
              id, project: resolvedTenantId, community: resolvedCommunityId, session: session.sessionKey,
            } });
          } : undefined}
          onOpenBootstrap={handleGoBootstrap}
          onBackHome={handleGoHome}
          onAuthorityRefresh={handleAuthorityRefresh}
        />
      );
      break;
    case "team":
      screen = (
        <TeamView
          tenantId={resolvedTenantId}
          communityId={resolvedCommunityId}
          currentSubjectId={session.subjectId}
          onAuthorityRefresh={handleAuthorityRefresh}
          onNavigate={handleNavigatePath}
          onBackHome={handleGoHome}
        />
      );
      break;
    case "diagnostics":
      screen = (
        <DiagnosticsView
          tenantId={resolvedTenantId}
          communityId={resolvedCommunityId}
          onNavigate={handleNavigatePath}
          onBackHome={handleGoHome}
        />
      );
      break;
    case "community":
    case "onboarding": {
      const project = home.activeProject;
      const operator = session.operatorUI;
      const manager = project && ["OWNER", "ADMIN"].includes(project.presentation_role);
      screen = (
        <OnboardingWorkspaceView
          key={operator ? JSON.stringify([
            session.sessionKey, project?.project_id, project?.community_id,
            project?.presentation_role, route.kind,
          ]) : undefined}
          initialStep={route.kind === "community" ? "home" : "landing"}
          initialCommunityId={operator ? project?.community_id : workspaceCommunityId}
          onNavigateForms={!operator || manager ? handleGoForms : undefined}
          onNavigateSettings={!operator || manager ? handleGoSettings : undefined}
          onNavigateOnboarding={handleGoOnboarding}
          onBackHome={handleGoHome}
        />
      );
      break;
    }
    case "forms":
      screen = (
        <FormConfigView
          initialCommunityId={session.operatorUI ? home.activeProject?.community_id : workspaceCommunityId}
          onNavigateCommunity={(cid) => {
            setWorkspaceCommunityId(cid);
            goTo({ kind: "community" });
          }}
          onBackHome={session.operatorUI ? handleBack : handleGoHome}
        />
      );
      break;
    case "analytics":
      screen = <AnalyticsView onBack={handleBack} />;
      break;
    case "entryControl":
      screen = session.operatorUI
        ? <ProjectEntryControl openProjects={() => goTo({ kind: "projects" })} />
        : <EntryControlView onBack={handleBack} />;
      break;
    case "queue":
      screen = (
        <DecisionQueueView
          key={resolvedTenantId}
          onBack={session.operatorUI ? undefined : handleBack}
          onOpenEntryControl={!session.operatorUI || canViewEntryControl ? handleGoEntryControl : undefined}
        />
      );
      break;
    case "spaces":
      screen = (
        <SpacesView
          locale={locale}
          activeTenantId={resolvedTenantId}
          subjectId={session.subjectId ?? ""}
          permittedActions={permittedActionIds}
          onGoOnboarding={handleGoOnboarding}
          onGoQueue={
            !session.operatorUI || (canViewQueue &&
              ["OWNER", "ADMIN", "MODERATOR"].includes(home.activeProject?.presentation_role ?? ""))
              ? handleGoQueue : undefined
          }
        />
      );
      break;
    case "migration":
      screen = (
        <MigrationView
          locale={locale}
          activeTenantId={resolvedTenantId}
          subjectId={session.subjectId ?? ""}
          permittedActions={permittedActionIds}
          onGoEntryControl={handleGoEntryControl}
          onGoSpaces={handleGoSpaces}
        />
      );
      break;
    case "moderation":
      screen = session.operatorUI ? (
        <ModerationHub key={JSON.stringify([resolvedTenantId,resolvedCommunityId,session.subjectId,route.page])}
          page={route.page} project={resolvedTenantId} community={resolvedCommunityId}
          locale={locale} actor={session.subjectId ?? ""} refresh={handleAuthorityRefresh}
          navigate={page => goTo({kind:"moderation",page})}
          support={() => goTo({kind:"support",project:true})} />
      ) : (
        <ModerationView
          key={JSON.stringify([resolvedTenantId, resolvedCommunityId])}
          operatorCommunityId={session.operatorUI ? resolvedCommunityId : undefined}
          locale={locale}
          activeTenantId={resolvedTenantId}
          subjectId={session.subjectId ?? ""}
          permittedActions={permittedActionIds}
          onGoEntryControl={handleGoEntryControl}
        />
      );
      break;
    case "rules":
      screen = (
        <RulesView
          initialBotId={rulesPermitted && route.fromBot &&
            route.fromBot.project === resolvedTenantId &&
            route.fromBot.community === resolvedCommunityId &&
            route.fromBot.session === session.sessionKey ? route.fromBot.id : undefined}
          locale={locale}
          activeTenantId={resolvedTenantId}
          communityId={resolvedCommunityId}
          subjectId={session.subjectId ?? ""}
          permittedActions={permittedActionIds}
          onGoModeration={handleGoModeration}
        />
      );
      break;
    case "protection":
      screen = (
        <ProtectionView
          locale={locale}
          activeTenantId={resolvedTenantId}
          subjectId={session.subjectId ?? ""}
          permittedActions={permittedActionIds}
          onGoModeration={handleGoModeration}
          onGoRules={handleGoRules}
        />
      );
      break;
    case "support":
      screen = (
        <SupportView
          openProjects={session.operatorUI ? () => goTo({ kind: "projects" }) : undefined}
          locale={locale}
          activeTenantId={resolvedTenantId}
          subjectId={session.subjectId ?? ""}
          permittedActions={permittedActionIds}
        />
      );
      break;
    case "profile":
      screen = (
        <ProfileView
          onSettings={handleGoSettings}
          locale={locale}
          activeTenantId={resolvedTenantId}
          subjectId={session.subjectId ?? ""}
          permittedActions={permittedActionIds}
        />
      );
      break;
    case "plans":
      screen = (
        <PlansView
          locale={locale}
          activeTenantId={resolvedTenantId}
          subjectId={session.subjectId ?? ""}
          permittedActions={permittedActionIds}
        />
      );
      break;
    case "owner":
      screen = <OwnerHome {...sharedRoleProps} />;
      break;
    case "admin":
      screen = <AdminHome {...sharedRoleProps} />;
      break;
    case "moderator":
      screen = <ModeratorHome {...sharedRoleProps} />;
      break;
    case "member":
      screen = <MemberApplicantHome {...sharedRoleProps} mode="member" />;
      break;
    case "applicant":
      screen = <MemberApplicantHome {...sharedRoleProps} mode="applicant" />;
      break;
    case "settings":
      screen = <SettingsView onBack={session.operatorUI ? undefined : handleBack} />;
      break;
    case "reentry":
      screen = (
        <ExternalReentryView
          onBack={handleBack}
          onVerified={() => {
            void home.refreshHome();
            goTo(resolveHomeRoute());
          }}
        />
      );
      break;
    case "participants":
      screen = session.operatorUI ? null : (
        <UnavailableView feature="default" onBack={handleBack} onGoHome={handleGoHome} />
      );
      break;
    case "unavailable":
      screen = (
        <UnavailableView
          feature={route.feature}
          onBack={handleBack}
          onGoHome={handleGoHome}
        />
      );
      break;
    case "unknown":
    default:
      screen = (
        <UnknownRouteView
          rawPath={route.rawPath}
          onBack={handleBack}
          onGoHome={handleGoHome}
        />
      );
      break;
  }

  if (session.operatorUI || session.runtimeEnvironment === null) {
    return <R7Trail.Provider value={historyDepth > 0 && !atRoot}>
      <Atlas key={JSON.stringify([session.subjectId, session.sessionId])} route={route} go={goTo} back={handleBack} logout={handleLogout}
      support={supportPermitted} profile={profilePermitted} plans={plansPermitted}
      tools={[
        ["analytics", locale === "en" ? "Analytics" : "Аналитика", canViewAnalytics],
        ["entryControl", locale === "en" ? "Access control" : "Контроль доступа", canViewEntryControl],
        ["queue", locale === "en" ? "Applications" : "Заявки", canViewQueue],
        ["migration", locale === "en" ? "Member transfer" : "Перенос участников", migrationPermitted],
        ["moderation", locale === "en" ? "Moderation" : "Модерация", moderationPermitted],
        ["rules", locale === "en" ? "Rules" : "Правила", rulesPermitted],
        ["protection", locale === "en" ? "Protection" : "Защита", protectionPermitted],
      ]}>{screen}</Atlas>
    </R7Trail.Provider>;
  }
  return (
    <AppShell
      currentRoute={route}
      bridgeSource={session.bridgeSource}
      authenticated={session.authenticated}
      canGoBack={canGoBack}
      onGoHome={handleGoHome}
      onGoSetup={handleGoSetup}
      onGoTeam={handleGoTeam}
      onGoDiagnostics={handleGoDiagnostics}
      onGoCommunity={handleGoCommunity}
      onGoForms={handleGoForms}
      onGoOnboarding={handleGoOnboarding}
      onGoAnalytics={handleGoAnalytics}
      canViewAnalytics={canViewAnalytics}
      onGoEntryControl={handleGoEntryControl}
      canViewEntryControl={canViewEntryControl}
      onGoQueue={handleGoQueue}
      canViewQueue={canViewQueue}
      onGoSpaces={handleGoSpaces}
      spacesPermitted={session.authenticated}
      onGoMigration={handleGoMigration}
      migrationPermitted={migrationPermitted}
      onGoModeration={handleGoModeration}
      moderationPermitted={moderationPermitted}
      onGoRules={handleGoRules}
      rulesPermitted={rulesPermitted}
      onGoProtection={handleGoProtection}
      protectionPermitted={protectionPermitted}
      onGoSupport={handleGoSupport}
      supportPermitted={supportPermitted}
      onGoProfile={handleGoProfile}
      profilePermitted={profilePermitted}
      onGoPlans={handleGoPlans}
      plansPermitted={plansPermitted}
      onGoSettings={handleGoSettings}
      onBack={handleBack}
      onLogout={handleLogout}
      onProjectSelected={handleProjectSelected}
    >
      {screen}
    </AppShell>
  );
}

function AppWithHomeAndPrefs({
  route,
  historyDepth,
  goTo,
  goBack,
  onUnauthenticated,
}: RoutedAppProps & { onUnauthenticated: () => void }) {
  const session = useSession();
  const home = useHome();

  const prefScope = useMemo<PreferencesScopeSelector>(() => {
    if (home.activeProjectId) {
      return { kind: "TENANT", tenant_id: home.activeProjectId };
    }
    return { kind: "GLOBAL_OWNER" };
  }, [home.activeProjectId]);

  const communityDefaultLocale = normalizeLocale(
    home.activeProject?.default_locale,
    "ru",
  );

  return (
    <PreferencesProvider
      authenticated={session.authenticated}
      scope={prefScope}
      communityDefaultLocale={communityDefaultLocale}
      onUnauthenticated={onUnauthenticated}
    >
      <AppRouterView
        route={route}
        historyDepth={historyDepth}
        goTo={goTo}
        goBack={goBack}
      />
    </PreferencesProvider>
  );
}

function AppWithSession() {
  const formExit = useRef<FormExit | null>(null);
  const session = useSession();
  const [route, setRoute] = useState<AppRoute>(() => getCurrentRoute());
  const [historyDepth, setHistoryDepth] = useState<number>(routeHistoryDepth);
  const routeRef = useRef<AppRoute>(route);
  routeRef.current = route;

  useEffect(() => {
    if (typeof window === "undefined") {
      return;
    }
    const handlePopState = () => {
      setRoute(getCurrentRoute());
      setHistoryDepth(routeHistoryDepth());
    };
    window.addEventListener("popstate", handlePopState);
    return () => {
      window.removeEventListener("popstate", handlePopState);
    };
  }, []);

  const commitRoute = useCallback((next: AppRoute, options?: { replace?: boolean }) => {
    navigateToRoute(next, options);
    setRoute(next);
    setHistoryDepth(routeHistoryDepth());
  }, []);

  const goTo = useCallback((next: AppRoute, options?: { replace?: boolean }) => {
    if (formExit.current && !options?.replace && next.kind !== "forms") {
      formExit.current(() => commitRoute(next, options));
      return;
    }
    commitRoute(next, options);
  }, [commitRoute]);

  const goBack = useCallback(
    (fallback: AppRoute) => {
      const leave = () => {
        if (typeof window !== "undefined" && historyDepth > 0) window.history.back();
        else commitRoute(fallback, { replace: true });
      };
      if (formExit.current) formExit.current(leave);
      else leave();
    },
    [commitRoute, historyDepth],
  );

  const handleSessionUnauthenticated = useCallback(() => {
    session.handleUnauthenticated();
    const kind = routeRef.current.kind;
    if (
      kind === "owner" ||
      kind === "admin" ||
      kind === "moderator" ||
      kind === "member" ||
      kind === "reentry"
    ) {
      goTo({ kind: "entry" }, { replace: true });
    }
  }, [goTo, session.handleUnauthenticated]);

  const homeSessionIdentityKey = session.operatorUI ? session.sessionKey :
    session.authenticated && session.subjectId
      ? `${session.subjectId}:${session.sessionId ?? "cookie"}:v${session.sessionVersion}`
      : null;

  return (
    <HomeProvider
      key={session.operatorUI ? session.sessionKey : undefined}
      authenticated={session.authenticated}
      sessionSubjectId={session.subjectId}
      sessionKey={homeSessionIdentityKey}
      defaultTenantId={session.operatorUI ? null : session.defaultTenantId}
      defaultCommunityId={session.operatorUI ? null : session.defaultCommunityId}
      onUnauthenticated={handleSessionUnauthenticated}
    >
      <PreparedRulesProvider key={session.operatorUI ? session.subjectId : undefined}>
      <FormExitContext.Provider value={formExit}>
      <AppWithHomeAndPrefs
        route={route}
        historyDepth={historyDepth}
        goTo={goTo}
        goBack={goBack}
        onUnauthenticated={handleSessionUnauthenticated}
      />
      </FormExitContext.Provider>
      </PreparedRulesProvider>
    </HomeProvider>
  );
}

export function App() {
  return (
    <LiveAnnouncerProvider>
      <SessionProvider>
        <AppWithSession />
      </SessionProvider>
    </LiveAnnouncerProvider>
  );
}

export default App;
