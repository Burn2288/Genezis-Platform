import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";

export type AnnouncePoliteness = "polite" | "assertive";

export interface LiveAnnouncerContextValue {
  announce: (message: string, politeness?: AnnouncePoliteness) => void;
  clear: () => void;
}

export interface LiveAnnouncerProviderProps {
  children: ReactNode;
}

const SR_ONLY_FALLBACK_STYLE: CSSProperties = {
  position: "absolute",
  width: "1px",
  height: "1px",
  padding: 0,
  margin: "-1px",
  overflow: "hidden",
  clip: "rect(0, 0, 0, 0)",
  whiteSpace: "nowrap",
  border: 0,
};

const DEFAULT_CONTEXT: LiveAnnouncerContextValue = {
  announce: () => undefined,
  clear: () => undefined,
};

const LiveAnnouncerContext = createContext<LiveAnnouncerContextValue>(DEFAULT_CONTEXT);

export function LiveAnnouncerProvider({ children }: LiveAnnouncerProviderProps) {
  const [politeMessage, setPoliteMessage] = useState<string>("");
  const [assertiveMessage, setAssertiveMessage] = useState<string>("");
  const politeTimerRef = useRef<number | null>(null);
  const assertiveTimerRef = useRef<number | null>(null);

  const clearTimers = useCallback(() => {
    if (typeof window === "undefined") {
      return;
    }
    if (politeTimerRef.current !== null) {
      window.clearTimeout(politeTimerRef.current);
      politeTimerRef.current = null;
    }
    if (assertiveTimerRef.current !== null) {
      window.clearTimeout(assertiveTimerRef.current);
      assertiveTimerRef.current = null;
    }
  }, []);

  useEffect(() => clearTimers, [clearTimers]);

  const clear = useCallback(() => {
    clearTimers();
    setPoliteMessage("");
    setAssertiveMessage("");
  }, [clearTimers]);

  const announce = useCallback(
    (message: string, politeness: AnnouncePoliteness = "polite") => {
      const normalized = message.trim();
      if (!normalized) {
        return;
      }

      if (politeness === "assertive") {
        if (typeof window !== "undefined" && assertiveTimerRef.current !== null) {
          window.clearTimeout(assertiveTimerRef.current);
          assertiveTimerRef.current = null;
        }
        // Clear then set on next tick so repeated identical announcements re-trigger AT.
        setAssertiveMessage("");
        if (typeof window !== "undefined") {
          assertiveTimerRef.current = window.setTimeout(() => {
            setAssertiveMessage(normalized);
            assertiveTimerRef.current = null;
          }, 16);
        } else {
          setAssertiveMessage(normalized);
        }
        return;
      }

      if (typeof window !== "undefined" && politeTimerRef.current !== null) {
        window.clearTimeout(politeTimerRef.current);
        politeTimerRef.current = null;
      }
      setPoliteMessage("");
      if (typeof window !== "undefined") {
        politeTimerRef.current = window.setTimeout(() => {
          setPoliteMessage(normalized);
          politeTimerRef.current = null;
        }, 16);
      } else {
        setPoliteMessage(normalized);
      }
    },
    [],
  );

  const value = useMemo<LiveAnnouncerContextValue>(
    () => ({ announce, clear }),
    [announce, clear],
  );

  return (
    <LiveAnnouncerContext.Provider value={value}>
      {children}
      <div
        className="sr-only"
        style={SR_ONLY_FALLBACK_STYLE}
        data-testid="live-announcer"
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >
        {politeMessage}
      </div>
      <div
        className="sr-only"
        style={SR_ONLY_FALLBACK_STYLE}
        data-testid="live-announcer-assertive"
        role="alert"
        aria-live="assertive"
        aria-atomic="true"
      >
        {assertiveMessage}
      </div>
    </LiveAnnouncerContext.Provider>
  );
}

export function useLiveAnnouncer(): LiveAnnouncerContextValue {
  return useContext(LiveAnnouncerContext);
}

export default LiveAnnouncerProvider;
