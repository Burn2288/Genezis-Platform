# DEV-25 Stream 8 Notes — A11y Focus, `LiveAnnouncer`, `SafeDialog`, and UI State Views

Owner: `s8`  
Exclusive S8 files:
- `apps/mini-app/src/a11y/focus.ts`
- `apps/mini-app/src/components/LiveAnnouncer.tsx`
- `apps/mini-app/src/components/SafeDialog.tsx`
- `apps/mini-app/src/components/StateViews.tsx`
- `docs/development/DEV-25/stream-8/NOTES.md`

Reference contract for Wave 2/3 peer streams (`s2`, `s4`, `s5`, `s6`, `s9`).

---

## 1. Focus Management (`apps/mini-app/src/a11y/focus.ts`)

- `FOCUSABLE_SELECTOR: string` — WCAG interactive element selector excluding disabled, hidden, and `tabindex="-1"` controls.
- `getFocusableElements(container: HTMLElement): HTMLElement[]` — returns connected, visible (`getComputedStyle` `display`/`visibility` checked; supports `position: fixed` modal dialogs), non-inert focusable descendants.
- `trapFocusKeyDown(event: KeyboardEvent, container: HTMLElement, onEscape?: () => void): void` — cycles `Tab` / `Shift+Tab` inside `container` and invokes `onEscape` on `Escape` (`preventDefault` + `stopPropagation`).
- `restoreFocus(previousElement: HTMLElement | null): void` — safely restores focus to the previously focused trigger element when still connected and visible.
- `focusHeadingOrMain(targetId?: string): void` — moves keyboard focus on route navigation to `targetId`, `main [data-route-heading="true"]`, `main h1`, `#main-content`, or `main` (skipping if an open `[role="dialog"][aria-modal="true"]` is active so focus is never stolen from modals).

---

## 2. Live Region Announcer (`apps/mini-app/src/components/LiveAnnouncer.tsx`)

- `LiveAnnouncerProvider` (`{ children: ReactNode }`) — wrap at top level in `App.tsx` (`s4`). Renders visually hidden `.sr-only` polite (`data-testid="live-announcer"`, `role="status"`, `aria-live="polite"`, `aria-atomic="true"`) and assertive (`data-testid="live-announcer-assertive"`, `role="alert"`, `aria-live="assertive"`, `aria-atomic="true"`) regions.
- `useLiveAnnouncer(): { announce(message: string, politeness?: "polite" | "assertive"): void; clear(): void }` — clears then sets on next tick so repeated identical announcements re-trigger assistive technology; safe no-op fallback if used outside provider.

---

## 3. Accessible Modal Dialog (`apps/mini-app/src/components/SafeDialog.tsx`)

```tsx
export interface SafeDialogProps {
  open: boolean;
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  description?: string;
  closeLabel?: string; // defaults to useI18n().t.dialog.closeLabel
  closeOnBackdrop?: boolean; // default true
  initialFocusRef?: RefObject<HTMLElement | null>;
  testId?: string; // default "safe-dialog"
}
```

Accessibility & responsive guarantees:
- `role="dialog"`, `aria-modal="true"`, unique `aria-labelledby`, optional `aria-describedby`.
- Captures `document.activeElement` on open, traps `Tab` / `Shift+Tab` + handles `Escape` via `trapFocusKeyDown`, locks body scroll while open, and restores exact trigger focus via `restoreFocus` on close/unmount.
- `data-testid="safe-dialog"` (configurable via `testId`) and `data-testid="dialog-close-btn"` (`>= 44px x 44px` touch target).
- Fits cleanly at `320px` CSS viewport (`maxWidth: min(520px, calc(100vw - 24px))`, `overflowX: hidden`, `overflowWrap: anywhere`, zero horizontal scroll).

---

## 4. Reusable UI State Views (`apps/mini-app/src/components/StateViews.tsx`)

All components use `useI18n()` from `../i18n`, non-color glyphs + semantic styling, `>= 44px` touch targets, and zero horizontal overflow at `320px`:

1. **`LoadingState`** (`data-testid="state-loading"`, `role="status"`, `aria-live="polite"`, `aria-busy="true"`):
   - Props: `{ message?: string; detail?: string; compact?: boolean; testId?: string }`
   - Text-driven with static glyph (`…`); zero distracting infinite animation under `prefers-reduced-motion` / `data-reduced-motion="true"`.
2. **`EmptyState`** (`data-testid="state-empty"`, `role="status"`, `aria-live="polite"`):
   - Props: `{ title?: string; message?: string; actionLabel?: string; onAction?: () => void; actionTestId?: string; children?: ReactNode; testId?: string }`
   - Neutral dashed card with `○` glyph, clearly distinct from `ErrorState`.
3. **`ReadyStateBadge`** (`data-testid="state-ready"`, `role="status"`):
   - Props: `{ label?: string; testId?: string }` (`✓` glyph + `t.states.ui.ready`).
4. **`ErrorState`** (`data-testid="state-error"`, `role="alert"`, `aria-live="assertive"`):
   - Props: `{ code?: string | null; message?: string; detail?: string; correlationId?: string | null; retryable?: boolean; onRetry?: () => void; retryLabel?: string; testId?: string }`
   - Translates `code` via `useI18n().translateErrorCode(code)`, renders safe `correlationId` in `data-testid="error-correlation-id"` (zero secrets/stack traces), and exposes `data-testid="state-retry-btn"` when `onRetry` is provided and `retryable !== false`.
5. **`OfflineLimitedBanner`** (`data-testid="state-offline"`, `role="status"`, `aria-live="polite"`):
   - Props: `{ cachedAt?: string | null; scopeLabel?: string; onRetry?: () => void; retryLabel?: string; testId?: string }`
   - Renders UTC timestamp via `formatUtcDateTime(cachedAt)` (`data-testid="offline-cached-at"`), optional scope (`data-testid="offline-scope-label"`), and explicit read-only / server-authority notice.
6. **`UnknownOutcomeBanner`** (`data-testid="state-unknown"`, `role="alert"`, `aria-live="assertive"`):
   - Props: `{ operationLabel?: string; correlationId?: string | null; onCheckState?: () => void; checkLabel?: string; testId?: string }`
   - Displays `t.states.ui.unknown` + `t.states.ui.noRetryOnUnknown`, optional `data-testid="unknown-correlation-id"`, and explicit manual read-back button (`data-testid="state-unknown-check-btn"`) — NEVER auto-resends mutations.
