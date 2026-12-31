import { useState } from "react";
import { useI18n } from "../i18n";
import { SafeDialog } from "./SafeDialog";

const paths: Record<string, string> = {
  up: 'M5 11l7-7 7 7M12 4v16',
  grid: 'M3 3h7v7H3ZM14 3h7v7h-7ZM3 14h7v7H3ZM14 14h7v7h-7Z',
  hybrid: 'M3 3h7v7H3ZM14 3h7v7h-7ZM3 15h18M3 20h18',
  handle: 'M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0M16 8v6a3 3 0 0 0 6 0v-2a10 10 0 1 0-5 8.66',
  download: 'M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4',
  team: 'M16 21v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2M9 3a4 4 0 1 0 .01 8A4 4 0 0 0 9 3M16 4q6 3 0 6M18 14q5 1 4 7',
  shield: 'M12 2 3 6v6q1 7 9 10 8-3 9-10V6ZM8 12l3 3 5-6',
  box: 'M3 6l9-4 9 4v12l-9 4-9-4ZM3 6l9 5 9-5M12 11v11',
  bot: 'M12 3v4M10 3h4M2 12v4M22 12v4M5 7h14v13H5ZM9 12v2M15 12v2M10 17h4',
  chat: 'M3 4h18v13H9l-6 5ZM7 9h10M7 13h6',
  log: 'M9 5h12M9 12h12M9 19h12M3 5h1M3 12h1M3 19h1',
  bell: 'M4 18h16l-2-4V9a6 6 0 0 0-12 0v5ZM10 21h4',
  set: 'M3 6h5m4 0h9M3 18h10m4 0h4M8 4h4v4H8ZM13 16h4v4h-4Z',
  graph: 'M3 20V4M3 20h18M6 15l5-6 4 3 6-8',
  go: 'M9 5l7 7-7 7',
  home: 'M3 10l9-8 9 8v11h-7v-7h-4v7H3Z',
  logo: 'M12 1 23 12 12 23 1 12ZM12 7l5 5-5 5-5-5Z',
  user: 'M12 3a4 4 0 1 0 .01 8A4 4 0 0 0 12 3M4 21q0-7 8-7t8 7',
  plus: 'M12 4v16M4 12h16',
  close: 'M5 5l14 14M5 19 19 5',
  bolt: 'M14 2 4 14h7l-1 8 10-13h-7Z',
};

export function R3Icon({ name, size = 19 }: { name: string; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none"
      stroke="currentColor" strokeLinejoin="round" strokeLinecap="round"
      strokeWidth="1.65" aria-hidden="true" focusable="false">
      <path d={Object.hasOwn(paths, name) ? paths[name] : paths.box} />
    </svg>
  );
}

interface ActionProps {
  icon: string;
  title: string;
  detail?: string;
  onClick: () => void;
  disabled?: boolean;
}

export function R3Row({ icon, title, detail, onClick, disabled }: ActionProps) {
  return (
    <button type="button" className="r3-row" disabled={disabled} onClick={onClick}>
      <span className="r3-icon"><R3Icon name={icon} /></span>
      <span><strong>{title}</strong>{detail && <small>{detail}</small>}</span>
      {!disabled && <R3Icon name="go" size={16} />}
    </button>
  );
}

export function R3Tile({ icon, title, detail, onClick, disabled }: ActionProps) {
  return (
    <button type="button" className="r3-tile" disabled={disabled} onClick={onClick}>
      <R3Icon name={icon} size={27} />
      <strong>{title}</strong>
      {detail && <small>{detail}</small>}
    </button>
  );
}

export function R3Title({ title, help }: { title: string; help: string }) {
  const [open, setOpen] = useState(false);
  const { locale } = useI18n();
  return (
    <div className="r3-title">
      <h1>{title}</h1>
      <button type="button" className="r3-question" aria-haspopup="dialog"
        aria-label={locale === "en" ? "Help" : "Справка"} onClick={() => setOpen(true)}>?</button>
      <SafeDialog open={open} title={title} onClose={() => setOpen(false)}>
        <p>{help}</p>
      </SafeDialog>
    </div>
  );
}
