/**
 * Keyboard focus management utilities for GENEZIS Mini App (WCAG 2.2 AA).
 * Handles dialog focus trapping, trigger focus restoration, and safe
 * route-change heading/main focus transfer without stealing focus from modals.
 */

export const FOCUSABLE_SELECTOR = [
  "a[href]",
  "area[href]",
  "button:not([disabled])",
  'input:not([disabled]):not([type="hidden"])',
  "select:not([disabled])",
  "textarea:not([disabled])",
  "summary",
  "iframe",
  '[tabindex]:not([tabindex="-1"])',
  '[contenteditable="true"]',
].join(", ");

function isElementVisibleAndFocusable(el: HTMLElement): boolean {
  if (!el.isConnected) {
    return false;
  }
  if (el.hasAttribute("hidden") || el.getAttribute("aria-hidden") === "true") {
    return false;
  }
  if (el.closest('[hidden], [aria-hidden="true"], [inert]')) {
    return false;
  }
  if (el.tabIndex < 0) {
    return false;
  }
  if (typeof window !== "undefined" && typeof window.getComputedStyle === "function") {
    const style = window.getComputedStyle(el);
    if (
      style.display === "none" ||
      style.visibility === "hidden" ||
      style.visibility === "collapse"
    ) {
      return false;
    }
  }
  return true;
}

export function getFocusableElements(container: HTMLElement): HTMLElement[] {
  const candidates = Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR));
  return candidates.filter(isElementVisibleAndFocusable);
}

export function trapFocusKeyDown(
  event: KeyboardEvent,
  container: HTMLElement,
  onEscape?: () => void,
): void {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    if (onEscape) {
      onEscape();
    }
    return;
  }

  if (event.key !== "Tab") {
    return;
  }

  const focusables = getFocusableElements(container);
  if (focusables.length === 0) {
    event.preventDefault();
    container.focus();
    return;
  }

  const first = focusables[0];
  const last = focusables[focusables.length - 1];
  const active =
    typeof document !== "undefined" && document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null;

  if (event.shiftKey) {
    if (!active || active === first || !container.contains(active)) {
      event.preventDefault();
      last.focus();
    }
    return;
  }

  if (!active || active === last || !container.contains(active)) {
    event.preventDefault();
    first.focus();
  }
}

export function restoreFocus(previousElement: HTMLElement | null): void {
  if (!previousElement || !previousElement.isConnected) {
    return;
  }
  if (
    previousElement.hasAttribute("hidden") ||
    previousElement.getAttribute("aria-hidden") === "true" ||
    previousElement.closest('[hidden], [aria-hidden="true"], [inert]')
  ) {
    return;
  }
  try {
    previousElement.focus({ preventScroll: false });
  } catch {
    try {
      previousElement.focus();
    } catch {
      // Ignore focus restoration error on detached/disabled targets.
    }
  }
}

export function focusHeadingOrMain(targetId?: string): void {
  if (typeof document === "undefined") {
    return;
  }

  const applyFocus = () => {
    // Never steal focus while a modal dialog is open.
    if (document.querySelector('[role="dialog"][aria-modal="true"]')) {
      return;
    }

    let target: HTMLElement | null = null;
    if (targetId) {
      target = document.getElementById(targetId);
    }
    if (!target) {
      target = document.querySelector<HTMLElement>(
        'main [data-route-heading="true"], main h1, [data-route-heading="true"], #main-content, main',
      );
    }
    if (!target || !target.isConnected) {
      return;
    }

    const hadTabIndex = target.hasAttribute("tabindex");
    if (!hadTabIndex && target.tabIndex < 0) {
      target.setAttribute("tabindex", "-1");
    }

    try {
      // Atlas already scrolls the route to the top. Scrolling its tall main
      // landmark into view again moves the back button above the viewport.
      target.focus({ preventScroll: target.matches(".atlas > main") });
    } catch {
      try {
        target.focus();
      } catch {
        // Ignore focus failure in non-interactive environments.
      }
    }
  };

  if (typeof window !== "undefined" && typeof window.requestAnimationFrame === "function") {
    window.requestAnimationFrame(applyFocus);
  } else {
    applyFocus();
  }
}
