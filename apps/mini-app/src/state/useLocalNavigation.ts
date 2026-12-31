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
      // A tap frequently lands on an SVG path inside a tile.
      if (!(e.target instanceof Element)) return;
      trigger = e.target.closest<HTMLElement>("button,a") ?? undefined;
      y = window.scrollY;
    };
    // A list can be shorter than its previous scroll offset while its
    // server projection is loading. Stop as soon as the user takes over.
    let cancelRestore = () => {};
    const stop = () => cancelRestore();
    const interrupts = ["wheel", "touchstart", "pointerdown", "keydown"];
    const restore = (top: number) => {
      const apply = () => {
        window.scrollTo({ top, behavior: "instant" });
        return Math.abs(window.scrollY - top) < 1;
      };
      if (apply() || typeof ResizeObserver === "undefined") return;
      const observer = new ResizeObserver(() => { if (apply()) stop(); });
      const timer = window.setTimeout(stop, 1800);
      cancelRestore = () => {
        clearTimeout(timer);
        observer.disconnect();
        interrupts.forEach(name => document.removeEventListener(name, stop, true));
        cancelRestore = () => {};
      };
      interrupts.forEach(name => document.addEventListener(name, stop, { capture: true, passive: true }));
      observer.observe(document.body);
    };
    const sync = () => {
      const modal = document.querySelector('dialog[open], [role="dialog"][aria-modal="true"]');
      const back = localBack();
      setAvailable(Boolean(back || modal));
      if (modal) { stop(); return; }
      const level = back?.closest<HTMLElement>("[data-r4-level]");
      const key = back ? level?.dataset.r4Level || "detail" : "";
      if (stack.at(-1)?.key === key) return;
      stop();
      const idx = stack.findIndex(entry => entry.key === key);
      if (idx >= 0) {
        const previous = stack[idx];
        stack.length = idx + 1;
        if (previous.trigger?.isConnected) previous.trigger.focus({ preventScroll: true });
        restore(previous.y);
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
      stop();
      observer.disconnect();
      document.removeEventListener("click", remember, true);
    };
  }, [path, scope]);
  return available;
}
