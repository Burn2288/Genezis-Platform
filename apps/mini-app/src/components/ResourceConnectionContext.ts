import { createContext } from "react";

// Reuse the owner's existing, device-bound setup without duplicating its form.
export const ResourceConnectionContext = createContext<{
  project: string; community: string; open: () => void;
} | null>(null);
