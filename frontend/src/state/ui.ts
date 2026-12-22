// Which screen is open, the header's search box, and which dropdown menu is
// open (only one at a time, closed by any click elsewhere).

import { createStore, useStore } from "../lib/store";

export type ScreenId =
  | "connect-settings"
  | "vin"
  | "dashboard"
  | "car-check"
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
  // Not screens of the 1:1 port: the Spaces prototype's pages.
  | "space"
  | "library"
  | "trash"
  | "recordings"
  | "alerts"
  | "cars";

/** Screens the header can search, and what the box says on each. */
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
  // The Spaces prototype's library.
  library: "Search Spaces",
  trash: "Search trash",
  recordings: "Search recordings",
  alerts: "Search alerts",
  cars: "Search cars",
  settings: "Search preferences",
};

export const ui = createStore({
  // Nothing works until a car is connected, so the app opens there.
  screen: "connect-settings" as ScreenId,
  /** The search box's text as typed. */
  searchText: "",
  /** Matches on the open screen, as that screen last counted them. */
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

/** Opens a screen from outside it, such as from a notice. */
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
