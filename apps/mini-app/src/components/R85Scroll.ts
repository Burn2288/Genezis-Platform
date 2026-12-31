import { useLayoutEffect, useRef } from "react";
import { routeHistoryDepth } from "../router";

// Atlas is scoped to one session. Keep offsets out of persistent storage.
export function useRouteScroll(kind: string) {
  const offsets = useRef(new Map<number, number>());
  const traversal = useRef(false);
  const depth = routeHistoryDepth();
  useLayoutEffect(() => {
    const previous = history.scrollRestoration;
    history.scrollRestoration = "manual";
    const mark = () => { traversal.current = true; };
    window.addEventListener("popstate", mark, true);
    return () => {
      window.removeEventListener("popstate", mark, true);
      history.scrollRestoration = previous;
    };
  }, []);

  useLayoutEffect(() => {
    const positions = offsets.current;
    if (!traversal.current) {
      for (const key of positions.keys()) if (key >= depth) positions.delete(key);
    }
    traversal.current = false;
    const top = positions.get(depth) ?? 0;
    const save = () => positions.set(depth, window.scrollY);
    window.addEventListener("scroll", save, { passive: true });
    // A returning list may still be loading. Stop retrying on user input.
    const observer = new ResizeObserver(restore);
    const inputs = ["wheel", "touchstart", "keydown", "pointerdown"];
    const timer = window.setTimeout(stop, 3000);
    function stop() {
      window.clearTimeout(timer);
      observer.disconnect();
      inputs.forEach(name => window.removeEventListener(name, stop, true));
    }
    function restore() {
      window.scrollTo({ top, left: 0, behavior: "instant" });
      if (window.scrollY >= top - 1) stop();
    }
    inputs.forEach(name => window.addEventListener(name, stop, true));
    observer.observe(document.body);
    restore();
    return () => {
      stop();
      window.removeEventListener("scroll", save);
    };
  }, [kind, depth]);
}

export function scrollBehavior(): ScrollBehavior {
  return document.documentElement.dataset.reducedMotion === "true" ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth";
}
