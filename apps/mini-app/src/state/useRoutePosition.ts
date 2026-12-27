import { useLayoutEffect, useRef } from "react";

// Retain only geometry. Never put form contents, account data or grants into history.
export function useRoutePosition(path: string, depth: number, scope: string | null) {
  const stack = useRef<Array<{ path: string; top: number }>>([]);
  useLayoutEffect(() => {
    stack.current = [];
  }, [scope]);

  useLayoutEffect(() => {
    if (!scope) return;
    const previous = stack.current[depth];
    const returning = stack.current.length > depth + 1 && previous?.path === path;
    const entry = returning ? previous : { path, top: 0 };
    stack.current.length = depth;
    stack.current.push(entry);
    const target = entry.top;
    let restoring = returning && target > 0;
    let observer: ResizeObserver | undefined;
    const stop = () => {
      restoring = false;
      observer?.disconnect();
    };
    const restore = () => {
      if (!restoring) return;
      window.scrollTo({ top: target, behavior: "instant" });
      if (Math.abs(window.scrollY - target) < 1) stop();
    };
    const remember = () => {
      if (!restoring) entry.top = window.scrollY;
    };
    // Wait for route focus and for lists loaded after the first paint.
    const frame = requestAnimationFrame(() => {
      if (!restoring) return;
      if (typeof ResizeObserver !== "undefined") {
        observer = new ResizeObserver(restore);
        observer.observe(document.body);
      }
      restore();
    });
    const timeout = window.setTimeout(stop, 1800);
    window.addEventListener("scroll", remember, { passive: true });
    const interrupts = ["pointerdown", "wheel", "touchstart", "keydown"];
    interrupts.forEach(event => window.addEventListener(event, stop, { passive: true }));
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timeout);
      stop();
      window.removeEventListener("scroll", remember);
      interrupts.forEach(event => window.removeEventListener(event, stop));
    };
  }, [path, depth, scope]);
}
