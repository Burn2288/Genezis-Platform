import { useState } from "react";
import { SafeDialog } from "./SafeDialog";
import "./R7Support.css";

export function R7Hint({ ru, title, detail }: {
  ru: boolean; title: string; detail: string;
}) {
  const [open, show] = useState(false);
  return <>
    <button type="button" className="r7-icon-action"
      aria-haspopup="dialog"
      aria-label={(ru ? "Справка · " : "Help · ") + title}
      onClick={() => show(true)}>?</button>
    <SafeDialog open={open} title={title} onClose={() => show(false)}>
      <p>{detail}</p>
    </SafeDialog>
  </>;
}

export function R7FAQLink({ en, compact }: { en: boolean; compact?: boolean }) {
  return <button type="button" className="r7-faq-link" onClick={e => {
    const scope = e.currentTarget.closest("[data-r7-help]");
    const heading = scope?.querySelector<HTMLElement>("[data-r7-faq]");
    if (!heading) return;
    heading.focus({preventScroll:true});
    heading.scrollIntoView({
      block:"start",
      behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches
        ? "instant" : "smooth",
    });
  }}>{compact ? "FAQ" : en ? "Frequently asked questions" : "Частые вопросы"}</button>;
}
