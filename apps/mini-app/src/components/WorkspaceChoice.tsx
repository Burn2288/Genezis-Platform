import type { Locale } from "../i18n";
import type { usePlatform } from "./Platform";

type Props = {
  locale: Locale;
  subjectId: string | null;
  platform: ReturnType<typeof usePlatform>;
  onChoose: () => void;
};

// Reopen Atlas's existing picker. reload clears the old context synchronously,
// so Atlas checks the new server response before showing any destinations.
export function WorkspaceChoice({ locale, subjectId, platform, onChoose }: Props) {
  const { context, allowed, error, reload } = platform;
  if (!subjectId || !allowed || error || context?.subject_id !== subjectId ||
      !context.rights.length || !context.spaces.some(s => s.kind === "personal") ||
      !context.spaces.some(s => s.kind === "platform")) return null;

  return (
    <button type="button" className="at-link r6-row" data-testid="workspace-choice"
      onClick={() => {
        reload();
        onChoose();
      }}>
      {locale === "ru" ? "Сменить пространство" : "Switch workspace"}
      <span aria-hidden="true">›</span>
    </button>
  );
}
