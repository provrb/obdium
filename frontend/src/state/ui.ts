// Which screen is open, the header's search box, and which dropdown menu is open.

import { createStore, useStore } from "../lib/store";

export type ScreenId =
  | "home"
  | "connect-settings"
  | "vin"
  | "dashboard"
  | "view-dtcs"
  | "readiness-tests"
  | "monitor-tests"
  | "maker-readings"
  | "computers"
  | "edit"
  | "graphs"
  | "agent"
  | "terminal"
  | "settings"
  | "space"
  | "library"
  | "trash"
  | "recordings"
  | "alerts"
  | "cars";

export const SEARCH_PLACEHOLDERS: Partial<Record<ScreenId, string>> = {
  // Shown in caps by forms.css.
  dashboard: "Search readings",
  "view-dtcs": "Search trouble codes",
  vin: "Search vehicle details",
  graphs: "Search live data",
  "readiness-tests": "Search monitors",
  "monitor-tests": "Search test results",
  "maker-readings": "Search manufacturer PIDs",
  computers: "Search control modules",
  edit: "Search PIDs by name or code",
  library: "Search Spaces",
  trash: "Search trash",
  recordings: "Search recordings",
  alerts: "Search alerts",
  cars: "Search cars",
  settings: "Search preferences",
};

export const ui = createStore({
  screen: "home" as ScreenId,
  searchText: "",
  matches: null as number | null,
  openDropdown: null as string | null,
});

/** Changing screens starts a fresh search. */
export function showScreen(screen: ScreenId) {
  if (ui.get().screen === screen) return;
  ui.set({ screen, searchText: "", matches: null });
}

// The shell asks about unsaved work before it leaves a page.
let navigate = showScreen;
export const setNavigator = (go: typeof showScreen) => void (navigate = go);

export const goToScreen = (screen: ScreenId) => navigate(screen);

/** The upper-cased search text if `screen` is open, else "". */
export function useSearchQuery(screen: ScreenId): string {
  return useStore(ui, (s) => (s.screen === screen ? s.searchText.trim().toUpperCase() : ""));
}

/** Called by a searchable screen with how many of its items match. */
export function reportMatches(screen: ScreenId, matches: number) {
  const state = ui.get();
  if (state.screen === screen && state.matches !== matches) ui.set({ matches });
}

export function toggleDropdown(id: string) {
  ui.set(({ openDropdown }) => ({ openDropdown: openDropdown === id ? null : id }));
}

export function closeDropdowns() {
  if (ui.get().openDropdown !== null) ui.set({ openDropdown: null });
}

document.addEventListener("click", closeDropdowns);
