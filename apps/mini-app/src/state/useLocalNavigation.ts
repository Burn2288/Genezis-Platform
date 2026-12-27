import { useLayoutEffect, useState } from "react";

export function localBack() {
  return Array.from(document.querySelectorAll<HTMLButtonElement>("main button[data-r4-back]"))
    .filter(button => button.getClientRects().length && !button.closest("[inert]")).pop();
}

// Only remember geometry and DOM references within this route and session.
export function useLocalNavigation(path: string, scope: string | null) {
  const [available, setAvailable] = useState(false);
  useLayoutEffect(() => {
    if (!scope) { setAvailable(false); return; }
    const stack: { key: string; y: number; trigger?: HTMLElement }[] = [];
    let y = window.scrollY;
    let trigger: HTMLElement | undefined;
    const remember = (e: MouseEvent) => {
      if (!(e.target instanceof HTMLElement)) return;
      trigger = e.target.closest<HTMLElement>("button,a") ?? undefined;
      y = window.scrollY;
    };
    const sync = () => {
      const modal = document.querySelector('dialog[open], [role="dialog"][aria-modal="true"]');
      const back = localBack();
      setAvailable(Boolean(back || modal));
      if (modal) return;
      const level = back?.closest<HTMLElement>("[data-r4-level]");
      const key = back ? level?.dataset.r4Level || "detail" : "";
      if (stack.at(-1)?.key === key) return;
      const idx = stack.findIndex(entry => entry.key === key);
      if (idx >= 0) {
        const previous = stack[idx];
        stack.length = idx + 1;
        if (previous.trigger?.isConnected) previous.trigger.focus({ preventScroll: true });
        window.scrollTo({ top: previous.y, behavior: "instant" });
      } else {
        const last = stack.at(-1);
        if (last) Object.assign(last, { y, trigger });
        stack.push({ key, y: 0 });
        if (!last || !level || document.activeElement?.matches("textarea,input,select")) return;
        const title = level.querySelector<HTMLElement>("h1,h2,h3,[data-route-heading]");
        if (title) {
          title.tabIndex = -1;
          title.focus({ preventScroll: true });
        }
        level.scrollIntoView({ block: "start", behavior: "instant" });
      }
    };
    const observer = new MutationObserver(sync);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true,
      attributeFilter: ["open", "hidden", "data-r4-level", "data-r4-back", "inert"] });
    document.addEventListener("click", remember, true);
    sync();
    return () => {
      observer.disconnect();
      document.removeEventListener("click", remember, true);
    };
  }, [path, scope]);
  return available;
}
