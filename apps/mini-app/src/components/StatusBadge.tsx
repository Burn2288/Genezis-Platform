import type { ReactNode } from "react";

export type StatusTone = "ok" | "info" | "warn" | "danger" | "neutral";

export interface StatusBadgeProps {
  tone: StatusTone;
  label: string;
  icon?: string;
  testId?: string;
  role?: "status" | "note";
  children?: ReactNode;
}

const DEFAULT_ICONS: Record<StatusTone, string> = {
  ok: "✓",
  info: "i",
  warn: "!",
  danger: "×",
  neutral: "•",
};

/**
 * Accessible non-color-only status badge: ALWAYS pairs a visible glyph icon
 * with localized text and semantic high-contrast styling.
 */
export function StatusBadge({
  tone,
  label,
  icon,
  testId,
  role,
  children,
}: StatusBadgeProps) {
  const glyph = icon ?? DEFAULT_ICONS[tone];
  return (
    <span
      className={`status-badge status-badge--${tone}`}
      data-tone={tone}
      data-testid={testId}
      role={role}
    >
      <span className="status-badge__icon" aria-hidden="true">
        {glyph}
      </span>
      <span>{label}</span>
      {children}
    </span>
  );
}

export default StatusBadge;
