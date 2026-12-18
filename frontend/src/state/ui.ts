// Which screen is open, the header's search box, and which dropdown menu is
// open (only one at a time, closed by any click elsewhere).

import { createStore, useStore } from "../lib/store";

export type ScreenId =
  | "connect-settings"
  | "vin"
  | "dashboard"
  | "view-dtcs"
  | "readiness-tests"
  | "edit"
  | "graphs"
  | "agent"
  | "terminal"
  | "settings"
  // Not screens of the 1:1 port: the Spaces prototype's pages.
  | "space"
  | "welcome"
  | "library";

/** Screens the header can search, and what the box says on each. */
export const SEARCH_PLACEHOLDERS: Partial<Record<ScreenId, string>> = {
  // Shown in caps by forms.css.
  dashboard: "Search readings",
  "view-dtcs": "Search trouble codes",
  vin: "Search vehicle details",
  graphs: "Search live data",
  "readiness-tests": "Search monitors",
  edit: "Search PIDs by name or code",
  // The Spaces prototype's library.
  library: "Search Spaces",
};

export const ui = createStore({
  // The app opens on the dashboard.
  screen: "dashboard" as ScreenId,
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
