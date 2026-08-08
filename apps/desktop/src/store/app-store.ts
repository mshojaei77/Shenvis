import { create } from "zustand";

export type AppView = "overview" | "dictation" | "models" | "ocr" | "settings";

type AppState = {
  activeView: AppView;
  setActiveView: (activeView: AppView) => void;
};

export const useAppStore = create<AppState>((set) => ({
  activeView: "overview",
  setActiveView: (activeView) => set({ activeView }),
}));
