import { createContext, type MutableRefObject } from "react";

// Only the mounted editor can postpone an interactive navigation.
export type FormExit = (leave: () => void) => void;
export const FormExitContext = createContext<MutableRefObject<FormExit | null> | null>(null);
