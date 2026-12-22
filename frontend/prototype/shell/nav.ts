// What the new navigation shows and remembers: the pages, the open Space,
// and the sidebar's width, collapsed state and open sections.

import { createStore } from "../../src/lib/store";
import { setNavigator, showScreen, ui, type ScreenId } from "../../src/state/ui";
import { appWindow } from "../../src/tauri";
import { createSpace, touchSpace } from "./library";

export type SectionId = "spaces" | "diagnostics" | "data" | "vehicle" | "tools";

export interface Page {
  screen: ScreenId;
  title: string;
  section: Exclude<SectionId, "spaces"> | null;
  /** Other words the palette finds it by. */
  aliases: string[];
}

export const PAGES: Page[] = [
  { screen: "home", title: "Home", section: null, aliases: ["quick scan", "car check", "full scan", "health check", "check everything", "scan all", "report", "inspection", "mileage", "overview", "start"] },
  { screen: "view-dtcs", title: "Trouble codes", section: "diagnostics", aliases: ["dtc", "codes", "check engine", "freeze frame", "mil"] },
  { screen: "readiness-tests", title: "Emissions readiness", section: "diagnostics", aliases: ["monitors", "i/m", "smog", "inspection"] },
  { screen: "monitor-tests", title: "Misfires & self-tests", section: "diagnostics", aliases: ["test results", "mode 06", "mode 6", "cylinder", "on-board tests", "limits"] },
  { screen: "dashboard", title: "Live data", section: "data", aliases: ["dashboard", "readings", "sensors", "gauges"] },
  { screen: "graphs", title: "Graphs", section: "data", aliases: ["charts", "plot"] },
  { screen: "recordings", title: "Recordings", section: "data", aliases: ["record", "playback", "replay", "log", "session", "drive"] },
  { screen: "alerts", title: "Alerts", section: "data", aliases: ["limits", "warnings", "thresholds", "alarm", "overheating"] },
  { screen: "maker-readings", title: "Manufacturer PIDs", section: "data", aliases: ["maker readings", "mode 22", "enhanced", "extended pids", "oem", "transmission", "obdb"] },
  { screen: "edit", title: "PID index", section: "data", aliases: ["supported pids", "custom pid", "add pid", "standard pids", "parameters"] },
  { screen: "cars", title: "My cars", section: "vehicle", aliases: ["vehicle profiles", "garage", "vehicles", "nickname"] },
  { screen: "vin", title: "Vehicle & VIN", section: "vehicle", aliases: ["vin", "decode", "car"] },
  { screen: "computers", title: "Control modules", section: "vehicle", aliases: ["computers", "ecus", "control units", "units", "network", "gateway"] },
  { screen: "terminal", title: "Terminal", section: "tools", aliases: ["console", "at commands", "elm327"] },
  { screen: "agent", title: "Agent access", section: "tools", aliases: ["mcp", "ai", "claude", "server"] },
  { screen: "settings", title: "Preferences", section: "tools", aliases: ["settings", "units", "options", "theme", "dark mode", "light mode"] },
  { screen: "connect-settings", title: "Connection", section: null, aliases: ["connect", "adapter", "serial port", "baud", "protocol"] },
  { screen: "library", title: "Spaces", section: null, aliases: ["library", "workspaces", "templates"] },
  { screen: "trash", title: "Trash", section: null, aliases: ["deleted spaces", "restore", "recover", "bin"] },
];

export const pageFor = (screen: ScreenId) => PAGES.find((page) => page.screen === screen);

const KEY = "obdium.prototype.nav";

interface Saved {
  collapsed: boolean;
  width: number;
  closed: SectionId[];
  showAllPinned: boolean;
  /** Space ids in the order they were dragged into. */
  order: string[];
}

function load(): Saved {
  const fallback: Saved = { collapsed: false, width: 236, closed: ["spaces"], showAllPinned: false, order: [] };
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
  /** A Space just made: it opens with its name ready to edit. */
  fresh: null as string | null,
  paletteOpen: false,
  dirty: false,
  leaving: null as null | (() => void),
  saving: false,
});

nav.subscribe(() => {
  const { collapsed, width, closed, showAllPinned, order } = nav.get();
  try { localStorage.setItem(KEY, JSON.stringify({ collapsed, width, closed, showAllPinned, order })); }
  catch { /* Navigation still works without local preferences. */ }
});

export function toggleCollapsed() {
  nav.set(({ collapsed }) => ({ collapsed: !collapsed }));
}

export function toggleSection(section: SectionId) {
  nav.set(({ closed }) => ({
    closed: closed.includes(section) ? closed.filter((s) => s !== section) : [...closed, section],
  }));
}

// Delay the action itself, including creation, until the user decides.
function defer(action: () => void) {
  if (nav.get().saving) return true;
  if (!nav.get().dirty) return false;
  nav.set({ leaving: action });
  return true;
}

/** Closes the app, after asking about a layout that isn't saved. */
export function closeWindow() {
  if (defer(() => appWindow().close())) return;
  appWindow().close();
}

export function openPage(screen: ScreenId) {
  if (defer(() => openPage(screen))) return;
  nav.set({ openSpace: null });
  showScreen(screen);
}

setNavigator(openPage);

export function openSpace(id: string) {
  if (nav.get().openSpace === id || defer(() => openSpace(id))) return;
  touchSpace(id);
  nav.set({ openSpace: id });
  // "space" is one screen whose content follows the open Space.
  if (ui.get().screen !== "space") showScreen("space");
}

/** Makes a Space from a template (or blank) and opens it. */
export async function createAndOpen(templateId?: string) {
  if (defer(() => void createAndOpen(templateId))) return;
  const id = await createSpace(templateId);
  if (!id) return;
  nav.set({ fresh: id });
  openSpace(id);
}
