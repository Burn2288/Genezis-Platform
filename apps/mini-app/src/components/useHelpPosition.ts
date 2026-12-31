import {useLayoutEffect, useRef} from "react";

// Keep the offset only for this mounted inbox and this navigation round trip.
export function useHelpPosition(id: string | undefined, listReady: boolean) {
  const previous = useRef<string | undefined>(undefined);
  const offset = useRef(0);
  useLayoutEffect(() => {
    if (!id && !listReady) return;
    if (previous.current !== id)
      window.scrollTo({top: id ? 0 : offset.current, behavior:"instant"});
    previous.current = id;
  }, [id, listReady]);
  return () => { offset.current = window.scrollY; };
}
