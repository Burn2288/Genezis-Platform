/**
 * History API Router under `/app/` base (DEV-25 S4).
 *
 * Supports direct URL entry, browser Back/Forward (`popstate`), unknown-route
 * fallback without redirect loops, and safe route preservation on page refresh.
 */

export const APP_BASE_PATH = "/app";

export const moderationPages = ["staff","ranks","commands","violations","restrictions","appeals","history"] as const;
export type ModerationPage = typeof moderationPages[number];

export type AppRoute =
  | { kind: "workspace" }
  | {kind:"platform"}
  | { kind: "create" }
  | { kind: "projects" }
  | { kind: "entry" }
  | { kind: "bootstrap" }
  | { kind: "setup"; links?: boolean; section?: "bots" | "groups" | "commands" | "journal" }
  | { kind: "team" }
  | { kind: "diagnostics" }
  | { kind: "community" }
  | { kind: "forms" }
  | { kind: "onboarding" }
  | { kind: "analytics" }
  | { kind: "entryControl" }
  | { kind: "queue" }
  | { kind: "participants" }
  | { kind: "spaces" }
  | { kind: "migration" }
  | { kind: "moderation"; page?: ModerationPage }
  // A bot chosen in Setup is a UI hint only. It never enters the URL or history state.
  | { kind: "rules"; fromBot?: { id: string; project: string; community: string; session: string } }
  | { kind: "protection" }
  | { kind: "support"; project?: boolean }
  | { kind: "profile"; project?: boolean }
  | { kind: "plans" }
  | { kind: "owner" }
  | { kind: "admin" }
  | { kind: "moderator" }
  | { kind: "member" }
  | { kind: "applicant" }
  | { kind: "settings" }
  | { kind: "reentry" }
  | { kind: "unavailable"; feature: string }
  | { kind: "unknown"; rawPath: string };

export type RoleRouteKind = "owner" | "admin" | "moderator" | "member" | "applicant";

export function routeToPath(route: AppRoute): string {
  switch (route.kind) {
    case "projects": return APP_BASE_PATH + "/projects";
    case "platform": return APP_BASE_PATH + "/platform";
    case "create": return APP_BASE_PATH + "/create";
    case "workspace": return APP_BASE_PATH + "/workspace";
    case "entry":
      return `${APP_BASE_PATH}/entry`;
    case "bootstrap":
      return `${APP_BASE_PATH}/bootstrap`;
    case "setup":
      return `${APP_BASE_PATH}/setup` + (route.section ? "/" + route.section : route.links ? "/groups" : "");
    case "team":
      return `${APP_BASE_PATH}/team`;
    case "diagnostics":
      return `${APP_BASE_PATH}/diagnostics`;
    case "community":
      return `${APP_BASE_PATH}/community`;
    case "forms":
      return `${APP_BASE_PATH}/forms`;
    case "onboarding":
      return `${APP_BASE_PATH}/onboarding`;
    case "analytics":
      return `${APP_BASE_PATH}/analytics`;
    case "entryControl":
      return `${APP_BASE_PATH}/entry-control`;
    case "participants":
      return `${APP_BASE_PATH}/participants`;
    case "queue":
      return `${APP_BASE_PATH}/queue`;
    case "spaces":
      return `${APP_BASE_PATH}/spaces`;
    case "migration":
      return `${APP_BASE_PATH}/migration`;
    case "moderation":
      return `${APP_BASE_PATH}/moderation` + (route.page ? "/" + route.page : "");
    case "rules":
      return `${APP_BASE_PATH}/rules`;
    case "protection":
      return `${APP_BASE_PATH}/protection`;
    case "support":
      return `${APP_BASE_PATH}/support${route.project ? "/project" : ""}`;
    case "profile":
      return `${APP_BASE_PATH}/profile${route.project ? "/project" : ""}`;
    case "plans":
      return `${APP_BASE_PATH}/plans`;
    case "owner":
      return `${APP_BASE_PATH}/owner`;
    case "admin":
      return `${APP_BASE_PATH}/admin`;
    case "moderator":
      return `${APP_BASE_PATH}/moderator`;
    case "member":
      return `${APP_BASE_PATH}/member`;
    case "applicant":
      return `${APP_BASE_PATH}/applicant`;
    case "settings":
      return `${APP_BASE_PATH}/settings`;
    case "reentry":
      return `${APP_BASE_PATH}/reentry`;
    case "unavailable": {
      const slug = sanitizeFeatureSlug(route.feature);
      return `${APP_BASE_PATH}/unavailable/${encodeURIComponent(slug)}`;
    }
    case "unknown":
      return route.rawPath.startsWith(APP_BASE_PATH)
        ? route.rawPath
        : `${APP_BASE_PATH}/not-found`;
  }
}

export function sanitizeFeatureSlug(raw: string): string {
  const cleaned = raw.trim().toLowerCase().replace(/[^a-z0-9_-]/g, "");
  return cleaned.length > 0 ? cleaned : "default";
}

export function parseRoutePath(pathname: string): AppRoute {
  const normalized = pathname.replace(/\/+$/, "") || "/";

  if (normalized === "/" || normalized === APP_BASE_PATH || normalized === `${APP_BASE_PATH}/entry`) {
    return { kind: "entry" };
  }

  if (!normalized.startsWith(`${APP_BASE_PATH}/`)) {
    return { kind: "unknown", rawPath: normalized };
  }

  const sub = normalized.slice(`${APP_BASE_PATH}/`.length);
  if (sub === "projects") return { kind: "projects" };
  if(sub==="platform") return {kind:"platform"};
  if (sub === "create") return { kind: "create" };
  if (sub === "workspace") return { kind: "workspace" };
  if (sub === "bootstrap") {
    return { kind: "bootstrap" };
  }
  if (sub.startsWith("setup/")) {
    const section = sub.slice(6);
    if (section==="bots"||section==="groups"||section==="commands"||section==="journal")
      return {kind:"setup", section, links:section==="groups"};
  }
  if (sub === "setup") {
    return { kind: "setup" };
  }
  if (sub === "team") {
    return { kind: "team" };
  }
  if (sub === "diagnostics") {
    return { kind: "diagnostics" };
  }
  if (sub === "community") {
    return { kind: "community" };
  }
  if (sub === "forms") {
    return { kind: "forms" };
  }
  if (sub === "onboarding") {
    return { kind: "onboarding" };
  }
  if (sub === "analytics") {
    return { kind: "analytics" };
  }
  if (sub === "entry-control") {
    return { kind: "entryControl" };
  }
  if (sub === "participants") return { kind: "participants" };
  if (sub === "queue") {
    return { kind: "queue" };
  }
  if (sub === "spaces") {
    return { kind: "spaces" };
  }
  if (sub === "migration") {
    return { kind: "migration" };
  }
  const page = moderationPages.find(key => sub === "moderation/" + key);
  if (page) return {kind:"moderation", page};
  if (sub === "moderation") {
    return { kind: "moderation" };
  }
  if (sub === "rules") {
    return { kind: "rules" };
  }
  if (sub === "protection") {
    return { kind: "protection" };
  }
  if (sub === "support/project") return {kind:"support", project:true};
  if (sub === "support") {
    return { kind: "support" };
  }
  if (sub === "profile/project") return {kind:"profile", project:true};
  if (sub === "profile") {
    return { kind: "profile" };
  }
  if (sub === "plans") {
    return { kind: "plans" };
  }
  if (sub === "owner") {
    return { kind: "owner" };
  }
  if (sub === "admin") {
    return { kind: "admin" };
  }
  if (sub === "moderator") {
    return { kind: "moderator" };
  }
  if (sub === "member") {
    return { kind: "member" };
  }
  if (sub === "applicant") {
    return { kind: "applicant" };
  }
  if (sub === "settings") {
    return { kind: "settings" };
  }
  if (sub === "reentry") {
    return { kind: "reentry" };
  }
  if (sub === "unavailable") {
    return { kind: "unavailable", feature: "default" };
  }
  if (sub.startsWith("unavailable/")) {
    const rest = sub.slice("unavailable/".length);
    if (rest.includes("/")) {
      return { kind: "unknown", rawPath: normalized };
    }
    try {
      return { kind: "unavailable", feature: sanitizeFeatureSlug(decodeURIComponent(rest)) };
    } catch {
      return { kind: "unavailable", feature: "default" };
    }
  }

  return { kind: "unknown", rawPath: normalized };
}

export function getCurrentRoute(): AppRoute {
  if (typeof window === "undefined") {
    return { kind: "entry" };
  }
  return parseRoutePath(window.location.pathname);
}

export function roleToRoute(
  role: string | null | undefined,
  authenticated: boolean,
): AppRoute {
  if (!authenticated) {
    return { kind: "applicant" };
  }
  switch ((role ?? "").toUpperCase()) {
    case "OWNER":
      return { kind: "owner" };
    case "ADMIN":
      return { kind: "admin" };
    case "MODERATOR":
      return { kind: "moderator" };
    case "MEMBER":
      return { kind: "member" };
    case "APPLICANT":
      return { kind: "applicant" };
    default:
      return { kind: "member" };
  }
}

export function isHomeRoute(route: AppRoute): boolean {
  return (
    route.kind === "owner" ||
    route.kind === "admin" ||
    route.kind === "moderator" ||
    route.kind === "member" ||
    route.kind === "applicant"
  );
}

const r7Document = typeof performance !== "undefined"
  ? performance.timeOrigin : Date.now();

export function routeHistoryDepth(): number {
  if (typeof window === "undefined") return 0;
  const state = window.history.state;
  return state?.r7Document === r7Document &&
    Number.isSafeInteger(state.r7Depth) && state.r7Depth >= 0
    ? state.r7Depth : 0;
}

export function navigateToRoute(route: AppRoute, options?: { replace?: boolean }): AppRoute {
  if (typeof window === "undefined") {
    return route;
  }
  const targetPath = routeToPath(route);
  const currentPath = window.location.pathname.replace(/\/+$/, "") || "/";
  if (currentPath === targetPath) {
    return route;
  }
  const depth = routeHistoryDepth();
  const marker = {
    routeKind: route.kind,
    r7Document,
    r7Depth: options?.replace ? depth : depth + 1,
  };
  if (options?.replace) {
    window.history.replaceState(marker, "", targetPath);
  } else {
    window.history.pushState(marker, "", targetPath);
  }
  return route;
}

export function navigateToPath(path: string, options?: { replace?: boolean }): AppRoute {
  const parsed = parseRoutePath(path);
  return navigateToRoute(parsed, options);
}
