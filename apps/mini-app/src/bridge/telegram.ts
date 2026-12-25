/**
 * DEV-25 S2: Vendored Telegram WebApp Bridge Adapter.
 *
 * - Reads `window.Telegram?.WebApp` loaded from `/app/vendor/telegram-web-app.js`
 *   (zero external runtime CDN dependencies).
 * - Safely binds Telegram `themeParams`, viewport heights, safe-area insets,
 *   and `BackButton` subscriptions.
 * - Explicitly distinguishes `TELEGRAM_WEBAPP`, `SYNTHETIC_ADAPTER` (loopback test host),
 *   and `BROWSER_FALLBACK` modes. Synthetic needs an explicit server capability;
 *   hostname alone never enables test entry.
 * - NEVER treats `initDataUnsafe` as server authority or persists raw initData to storage.
 */

export type TelegramBridgeSource =
  | "TELEGRAM_WEBAPP"
  | "SYNTHETIC_ADAPTER"
  | "BROWSER_FALLBACK";

export interface TelegramSafeAreaInset {
  top?: number;
  bottom?: number;
  left?: number;
  right?: number;
}

export interface TelegramThemeParams {
  bg_color?: string;
  secondary_bg_color?: string;
  text_color?: string;
  hint_color?: string;
  link_color?: string;
  button_color?: string;
  button_text_color?: string;
  header_bg_color?: string;
  accent_text_color?: string;
  section_bg_color?: string;
}

export interface TelegramBackButton {
  isVisible?: boolean;
  show: () => void;
  hide: () => void;
  onClick: (cb: () => void) => void;
  offClick: (cb: () => void) => void;
}

export interface TelegramWebAppLike {
  close?: () => void;
  initData?: string;
  version?: string;
  platform?: string;
  colorScheme?: "light" | "dark";
  themeParams?: TelegramThemeParams;
  viewportHeight?: number;
  viewportStableHeight?: number;
  safeAreaInset?: TelegramSafeAreaInset;
  contentSafeAreaInset?: TelegramSafeAreaInset;
  BackButton?: TelegramBackButton;
  ready?: () => void;
  expand?: () => void;
  onEvent?: (eventType: string, callback: () => void) => void;
  offEvent?: (eventType: string, callback: () => void) => void;
}

interface WindowWithTelegram extends Window {
  Telegram?: {
    WebApp?: TelegramWebAppLike;
  };
}

export interface TelegramBridgeInfo {
  readonly source: TelegramBridgeSource;
  readonly isTelegram: boolean;
  readonly isSyntheticLoopback: boolean;
  readonly rawInitData: string | null;
  readonly colorScheme: "light" | "dark";
  readonly viewportHeight: number;
  readonly viewportStableHeight: number;
  readonly platform: string;
  readonly version: string;
}

function getWebApp(): TelegramWebAppLike | null {
  if (typeof window === "undefined") {
    return null;
  }
  const win = window as WindowWithTelegram;
  return win.Telegram?.WebApp ?? null;
}

export function closeMiniApp(): void {
  // Clients without close support still have the Telegram window control.
  try { getWebApp()?.close?.(); } catch { /* use the visible instructions */ }
}

export function canCloseMiniApp(): boolean {
  return typeof getWebApp()?.close === "function";
}

function isLoopbackHost(): boolean {
  if (typeof window === "undefined" || !window.location) {
    return false;
  }
  const host = window.location.hostname;
  return host === "127.0.0.1" || host === "localhost" || host === "::1";
}

function isSafeCssColor(value: unknown): value is string {
  if (typeof value !== "string") {
    return false;
  }
  return /^#[0-9a-fA-F]{3,8}$/.test(value.trim());
}

function sanitizePx(value: unknown): string {
  if (typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 2000) {
    return `${Math.round(value)}px`;
  }
  return "0px";
}

function applyThemeAndViewport(wa: TelegramWebAppLike | null): void {
  if (typeof document === "undefined") {
    return;
  }
  const root = document.documentElement;
  const fallbackHeight = typeof window !== "undefined" ? window.innerHeight : 640;
  const vh =
    wa && typeof wa.viewportHeight === "number" && wa.viewportHeight > 0
      ? wa.viewportHeight
      : fallbackHeight;
  const vsh =
    wa && typeof wa.viewportStableHeight === "number" && wa.viewportStableHeight > 0
      ? wa.viewportStableHeight
      : vh;

  root.style.setProperty("--tg-viewport-height", `${Math.round(vh)}px`);
  root.style.setProperty("--tg-viewport-stable-height", `${Math.round(vsh)}px`);

  const safeBottom =
    (wa?.safeAreaInset?.bottom ?? 0) + (wa?.contentSafeAreaInset?.bottom ?? 0);
  const safeTop =
    (wa?.safeAreaInset?.top ?? 0) + (wa?.contentSafeAreaInset?.top ?? 0);
  root.style.setProperty("--safe-top", sanitizePx(safeTop));
  root.style.setProperty("--safe-bottom", sanitizePx(safeBottom));

  for (const side of ["left","right"] as const) {
    root.style.setProperty("--safe-"+side,sanitizePx((wa?.safeAreaInset?.[side]??0)+(wa?.contentSafeAreaInset?.[side]??0)));
  }
  if (wa?.colorScheme) root.dataset.telegramScheme = wa.colorScheme;
  if (!wa?.themeParams) {
    return;
  }
  const tp = wa.themeParams;
  const mappings: Array<[string, unknown]> = [
    ["--tg-theme-bg-color", tp.bg_color],
    ["--tg-theme-secondary-bg-color", tp.secondary_bg_color],
    ["--tg-theme-text-color", tp.text_color],
    ["--tg-theme-hint-color", tp.hint_color],
    ["--tg-theme-link-color", tp.link_color],
    ["--tg-theme-button-color", tp.button_color],
    ["--tg-theme-button-text-color", tp.button_text_color],
    ["--tg-theme-header-bg-color", tp.header_bg_color],
    ["--tg-theme-accent-text-color", tp.accent_text_color],
    ["--tg-theme-section-bg-color", tp.section_bg_color],
  ];
  for (const [varName, rawColor] of mappings) {
    if (isSafeCssColor(rawColor)) {
      root.style.setProperty(varName, rawColor.trim());
    }
  }
}

let bridgeListenersBound = false;

export function initTelegramBridge(syntheticEntryAvailable = false): TelegramBridgeInfo {
  const wa = getWebApp();
  const hasRealTelegramInit =
    wa !== null && typeof wa.initData === "string" && wa.initData.trim().length > 0;
  const loopback = isLoopbackHost();

  const source: TelegramBridgeSource = hasRealTelegramInit
    ? "TELEGRAM_WEBAPP"
    : loopback && syntheticEntryAvailable
      ? "SYNTHETIC_ADAPTER"
      : "BROWSER_FALLBACK";

  if (wa) {
    try {
      wa.ready?.();
      wa.expand?.();
    } catch {
      // Non-fatal in non-Telegram preview environments.
    }
  }

  applyThemeAndViewport(wa);

  if (!bridgeListenersBound && typeof window !== "undefined") {
    bridgeListenersBound = true;
    const sync = () => applyThemeAndViewport(getWebApp());
    window.addEventListener("resize", sync);
    try {
      wa?.onEvent?.("viewportChanged", sync);
      wa?.onEvent?.("themeChanged", sync);
      wa?.onEvent?.("safeAreaChanged", sync);
      wa?.onEvent?.("contentSafeAreaChanged", sync);
    } catch {
      // Ignore unsupported event subscriptions in older WebApp containers.
    }
  }

  const fallbackHeight = typeof window !== "undefined" ? window.innerHeight : 640;
  return {
    source,
    isTelegram: hasRealTelegramInit,
    isSyntheticLoopback: loopback && syntheticEntryAvailable && !hasRealTelegramInit,
    rawInitData: hasRealTelegramInit ? wa.initData! : null,
    colorScheme: wa?.colorScheme === "dark" ? "dark" : "light",
    viewportHeight:
      wa && typeof wa.viewportHeight === "number" && wa.viewportHeight > 0
        ? wa.viewportHeight
        : fallbackHeight,
    viewportStableHeight:
      wa && typeof wa.viewportStableHeight === "number" && wa.viewportStableHeight > 0
        ? wa.viewportStableHeight
        : fallbackHeight,
    platform: wa?.platform && wa.platform.length > 0 ? wa.platform : "browser",
    version: wa?.version && wa.version.length > 0 ? wa.version : "0.0",
  };
}

let activeBackCallback: (() => void) | null = null;

/**
 * Synchronizes Telegram native `BackButton` visibility and click handler.
 * Returns a cleanup function detaching the callback.
 */
export function setTelegramBackButton(
  visible: boolean,
  onClick?: () => void,
): () => void {
  const wa = getWebApp();
  const bb = wa?.BackButton;
  if (!bb) {
    return () => {};
  }

  try {
    if (activeBackCallback) {
      bb.offClick(activeBackCallback);
      activeBackCallback = null;
    }
    if (visible && onClick) {
      activeBackCallback = onClick;
      bb.onClick(onClick);
      bb.show();
    } else {
      bb.hide();
    }
  } catch {
    // Ignore errors when WebApp BackButton is unavailable.
  }

  return () => {
    try {
      if (onClick && activeBackCallback === onClick) {
        bb.offClick(onClick);
        activeBackCallback = null;
      }
      bb.hide();
    } catch {
      // Ignore cleanup errors.
    }
  };
}

/** Official API: https://core.telegram.org/bots/telegram-login.
 * Only opaque id_token reaches the server verifier; callback.user is ignored.
 * Load the fixed SDK only after a dedicated bootstrap begin, before login click.
 */
interface InstalledTelegramLogin {
  auth: (options: { client_id: number; scope: ["profile"]; nonce: string }, callback: (result: unknown) => void) => void;
  close?: () => void;
}
function installedProviderClient(): InstalledTelegramLogin | null {
  if (typeof window === "undefined") return null;
  const client = (window as Window & { Telegram?: { Login?: InstalledTelegramLogin } }).Telegram?.Login;
  return client && typeof client.auth === "function" ? client : null;
}
export function hasInstalledTelegramProviderClient(): boolean {
  return installedProviderClient() !== null;
}
const PROVIDER_SDK_URL = "https://oauth.telegram.org/js/telegram-login.js?6";
let providerSdkLoad: Promise<void> | null = null;
export function loadTelegramProviderClient(): Promise<void> {
  if (providerSdkLoad) return providerSdkLoad;
  providerSdkLoad = new Promise((resolve, reject) => {
    const script = document.createElement("script");
    let completed = false;
    const finish = (loaded: boolean) => {
      if (completed) return;
      completed = true;
      globalThis.clearTimeout(timer);
      script.onload = null;
      script.onerror = null;
      if (loaded && installedProviderClient()) resolve();
      else reject({ code: "PROVIDER_CLIENT_UNAVAILABLE", retryable: false });
    };
    const timer = globalThis.setTimeout(() => finish(false), 15_000);
    script.src = PROVIDER_SDK_URL;
    script.async = true;
    script.onload = () => finish(true);
    script.onerror = () => finish(false);
    document.head.appendChild(script);
  });
  return providerSdkLoad;
}
let providerPopupPending = false;
export function openInstalledTelegramProviderLogin(clientId: string, nonce: string): Promise<string> {
  const client = installedProviderClient();
  if (!client || providerPopupPending) {
    return Promise.reject({ code: "PROVIDER_CLIENT_UNAVAILABLE", retryable: false });
  }
  const numericClientId = Number(clientId);
  if (!Number.isSafeInteger(numericClientId) || numericClientId <= 0 || String(numericClientId) !== clientId
      || !/^[1-9][0-9]{0,19}$/.test(clientId) || !/^[A-Za-z0-9_-]{43}$/.test(nonce)) {
    return Promise.reject({ code: "INVALID_RESPONSE", retryable: false });
  }
  providerPopupPending = true;
  return new Promise((resolve, reject) => {
    let completed = false;
    const finish = (token?: string) => {
      if (completed) return;
      completed = true;
      globalThis.clearTimeout(timer);
      providerPopupPending = false;
      if (token) resolve(token);
      else reject({ code: "PROVIDER_LOGIN_INCOMPLETE", retryable: false });
    };
    const timer = globalThis.setTimeout(() => {
      try { client.close?.(); } catch { /* No provider payload logging. */ }
      finish();
    }, 180_000);
    try {
      // Omit request_access: profile only, never phone/write permissions.
      client.auth({ client_id: numericClientId, scope: ["profile"], nonce }, (result) => {
        if (!result || typeof result !== "object") { finish(); return; }
        const token = (result as { id_token?: unknown }).id_token;
        if (typeof token !== "string" || token.length < 32 || token.length > 16384
            || !/^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/.test(token)) { finish(); return; }
        finish(token);
      });
    } catch { finish(); }
  });
}

export function onMiniAppDeactivated(stop: () => void) {
  const app = getWebApp();
  app?.onEvent?.("deactivated", stop);
  return () => app?.offEvent?.("deactivated", stop);
}
