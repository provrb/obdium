// What the new navigation shows and remembers: the pages, the open Space,
// and the sidebar's width, collapsed state and open sections.

import { createStore } from "../../src/lib/store";
import { showScreen, ui, type ScreenId } from "../../src/state/ui";
import { touchSpace } from "./library";

export type SectionId = "spaces" | "diagnostics" | "vehicle" | "tools";

export interface Page {
  screen: ScreenId;
  title: string;
  section: Exclude<SectionId, "spaces"> | null;
  /** Other words the palette finds it by. */
  aliases: string[];
}

export const PAGES: Page[] = [
  { screen: "dashboard", title: "Live data", section: "diagnostics", aliases: ["dashboard", "readings", "sensors", "gauges"] },
  { screen: "graphs", title: "Graphs", section: "diagnostics", aliases: ["charts", "plot"] },
  { screen: "view-dtcs", title: "Trouble codes", section: "diagnostics", aliases: ["dtc", "codes", "check engine", "freeze frame", "mil"] },
  { screen: "readiness-tests", title: "Readiness", section: "diagnostics", aliases: ["monitors", "i/m", "emissions", "smog"] },
  { screen: "vin", title: "Vehicle & VIN", section: "vehicle", aliases: ["vin", "decode", "car"] },
  { screen: "edit", title: "PIDs", section: "vehicle", aliases: ["supported pids", "custom pid", "parameters"] },
  { screen: "terminal", title: "Terminal", section: "tools", aliases: ["console", "at commands", "elm327"] },
  { screen: "agent", title: "Agent access", section: "tools", aliases: ["mcp", "ai", "claude", "server"] },
  { screen: "settings", title: "Preferences", section: "tools", aliases: ["settings", "units", "options"] },
  { screen: "connect-settings", title: "Connection", section: null, aliases: ["connect", "adapter", "serial port", "baud", "protocol"] },
  { screen: "library", title: "Spaces", section: null, aliases: ["library", "workspaces", "templates"] },
];

export const pageFor = (screen: ScreenId) => PAGES.find((page) => page.screen === screen);

const KEY = "obdium.prototype.nav";

interface Saved {
  collapsed: boolean;
  width: number;
  closed: SectionId[];
  showAllPinned: boolean;
}

function load(): Saved {
  const fallback: Saved = { collapsed: false, width: 236, closed: [], showAllPinned: false };
  try {
    return { ...fallback, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
  } catch {
    return fallback;
  }
}

export const MIN_WIDTH = 200;
export const MAX_WIDTH = 320;
export const RAIL_WIDTH = 52;

export const nav = createStore({
  ...load(),
  openSpace: null as string | null,
  paletteOpen: false,
});

nav.subscribe(() => {
  const { collapsed, width, closed, showAllPinned } = nav.get();
  localStorage.setItem(KEY, JSON.stringify({ collapsed, width, closed, showAllPinned }));
});

export function toggleCollapsed() {
  nav.set(({ collapsed }) => ({ collapsed: !collapsed }));
}

export function toggleSection(section: SectionId) {
  nav.set(({ closed }) => ({
    closed: closed.includes(section) ? closed.filter((s) => s !== section) : [...closed, section],
  }));
}

export function openPage(screen: ScreenId) {
  nav.set({ openSpace: null });
  showScreen(screen);
}

export function openSpace(id: string) {
  touchSpace(id);
  nav.set({ openSpace: id });
  // "space" is one screen whose content follows the open Space.
  if (ui.get().screen !== "space") showScreen("space");
}
