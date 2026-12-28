import { useEffect, useId, useRef, type ReactNode, type RefObject } from "react";
import { getFocusableElements, restoreFocus, trapFocusKeyDown } from "../a11y/focus";
import { useI18n } from "../i18n";

export interface SafeDialogProps {
  open: boolean;
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  description?: string;
  closeLabel?: string;
  closeOnBackdrop?: boolean;
  initialFocusRef?: RefObject<HTMLElement | null>;
  testId?: string;
}

export function SafeDialog({
  open,
  title,
  onClose,
  children,
  footer,
  description,
  closeLabel,
  closeOnBackdrop = true,
  initialFocusRef,
  testId = "safe-dialog",
}: SafeDialogProps) {
  const { t } = useI18n();
  const titleId = useId();
  const descriptionId = useId();
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const onCloseRef = useRef<() => void>(onClose);

  onCloseRef.current = onClose;

  useEffect(() => {
    if (!open || typeof document === "undefined") {
      return;
    }

    previousFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;

    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";

    const moveInitialFocus = () => {
      const dialogEl = dialogRef.current;
      if (!dialogEl) {
        return;
      }
      const preferred = initialFocusRef?.current;
      if (preferred && dialogEl.contains(preferred)) {
        preferred.focus();
        return;
      }
      const focusables = getFocusableElements(dialogEl);
      if (focusables.length > 0) {
        focusables[0].focus();
        return;
      }
      if (closeButtonRef.current) {
        closeButtonRef.current.focus();
        return;
      }
      dialogEl.focus();
    };

    const rafId =
      typeof window !== "undefined" && typeof window.requestAnimationFrame === "function"
        ? window.requestAnimationFrame(moveInitialFocus)
        : null;
    if (rafId === null) {
      moveInitialFocus();
    }

    const handleKeyDown = (event: KeyboardEvent) => {
      const dialogEl = dialogRef.current;
      // The browser manages focus and Escape in a nested native detail dialog.
      if (!dialogEl || dialogEl.querySelector('dialog[open], [role="dialog"][aria-modal="true"]')) {
        return;
      }
      trapFocusKeyDown(event, dialogEl, () => onCloseRef.current());
    };

    document.addEventListener("keydown", handleKeyDown, true);

    return () => {
      if (rafId !== null && typeof window !== "undefined") {
        window.cancelAnimationFrame(rafId);
      }
      document.removeEventListener("keydown", handleKeyDown, true);
      document.body.style.overflow = prevOverflow;
      const toRestore = previousFocusRef.current;
      previousFocusRef.current = null;
      restoreFocus(toRestore);
    };
  }, [open, initialFocusRef]);

  if (!open) {
    return null;
  }

  const resolvedCloseLabel = closeLabel ?? t.dialog.closeLabel;

  return (
    <div
      className="safe-dialog-backdrop"
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 1000,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
          padding: "var(--r6-inset-top, 12px) 12px var(--r6-inset-bottom, 12px)",
        boxSizing: "border-box",
        backgroundColor: "rgba(15, 23, 42, 0.55)",
      }}
      onClick={(ev) => {
        if (closeOnBackdrop && ev.target === ev.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={description ? descriptionId : undefined}
        data-testid={testId}
        tabIndex={-1}
        className="safe-dialog card stack-sm"
        style={{
          width: "100%",
          maxWidth: "min(520px, calc(100vw - 24px))",
          maxHeight: "calc(100dvh - var(--r6-inset-top, 12px) - var(--r6-inset-bottom, 12px))",
          overflowY: "auto",
          overflowX: "hidden",
          minWidth: 0,
          boxSizing: "border-box",
          backgroundColor: "var(--surface-elevated, #FFFFFF)",
          color: "var(--ink-primary, #0F172A)",
          border: "1px solid var(--border-subtle, #E2E8F0)",
          borderRadius: "14px",
          padding: "12px",
          boxShadow: "0 20px 45px rgba(15, 23, 42, 0.24)",
        }}
      >
        <div className="r6-dialog-heading"
          style={{
            display: "flex",
            alignItems: "flex-start",
            justifyContent: "space-between",
            gap: "12px",
            minWidth: 0,
          }}
        >
          <h2
            id={titleId}
            style={{
              flex: "1 1 0%",
              margin: 0,
              fontSize: "1rem",
              fontWeight: 600,
              lineHeight: 1.35,
              minWidth: 0,
              overflowWrap: "anywhere",
            }}
          >
            {title}
          </h2>
          <button
            ref={closeButtonRef}
            type="button"
            className="btn btn-secondary touch-target r7-icon-action"
            data-testid="dialog-close-btn"
            aria-label={resolvedCloseLabel}
            onClick={onClose}
            style={{
              minWidth: "44px",
              minHeight: "44px",
              flex: "0 0 44px",
              width: "44px",
              height: "44px",
              boxSizing: "border-box",
              display: "inline-flex",
              alignItems: "center",
              justifyContent: "center",
              fontWeight: 400,
              fontSize: "1rem",
              border: "none",
              borderRadius: "50%",
              background: "var(--r3-soft, var(--accent-soft))",
              padding: 0,
            }}
          >
            <span aria-hidden="true">×</span>
          </button>
        </div>

        {description && (
          <p
            id={descriptionId}
            className="text-muted"
            style={{ margin: 0, fontSize: "0.9375rem", overflowWrap: "anywhere" }}
          >
            {description}
          </p>
        )}

        <div
          className="safe-dialog__body stack-sm"
          style={{ minWidth: 0, overflowWrap: "anywhere" }}
        >
          {children}
        </div>

        {footer && (
          <div
            className="safe-dialog__footer"
            style={{
              display: "flex",
              flexWrap: "wrap",
              justifyContent: "flex-end",
              gap: "8px",
              marginTop: "8px",
              minWidth: 0,
            }}
          >
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}

export default SafeDialog;
