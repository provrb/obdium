// The library index the sidebar, palette and library read: one small entry
// per Space, never a Space's document. An entry carries its layout as
// rectangles and widget kinds, enough to draw a preview with no data in it.
// It comes from the backend's Space store (src/spaces/api.ts); in the
// prototype the mock backend generates it (a count picked in the viewer).

import { createStore } from "../../src/lib/store";
import * as api from "../../src/spaces/api";
import type { TrashEntry } from "../../src/spaces/types";
import { endNotice, notify } from "../../src/state/notifications";
import { newDocument, toSpaceEntry } from "../space/convert";
import type { Widget } from "../space/document";
import { templateWidgets } from "../space/templates";

/** "unknown" is a kind made by a newer OBDium: shown as a placeholder and
 *  kept as it is. */
export type WidgetKind = "value" | "graph" | "gauge" | "bar" | "list" | "status" | "codes" | "readiness" | "vehicle" | "tires" | "notes" | "unknown";

/** A widget's place on the Space's 12-column grid. */
export interface LayoutRect {
  x: number;
  y: number;
  w: number;
  h: number;
  kind: WidgetKind;
}

export interface SpaceEntry {
  id: string;
  name: string;
  accent: Accent;
  pinned: boolean;
  /** Made by a newer OBDium: it can be opened, not changed. */
  readOnly: boolean;
  revision: number;
  layout: LayoutRect[];
  /** Milliseconds since the epoch; 0 if never opened. */
  updatedAt: number;
  openedAt: number;
}

/** Each theme has its own shade of these (src/lib/themes.ts). */
export const ACCENTS = {
  grey: "var(--dim)",
  blue: "var(--blue)",
  green: "var(--good)",
  amber: "var(--warn)",
  red: "var(--bad)",
  violet: "var(--violet)",
  teal: "var(--teal)",
  pink: "var(--pink)",
} as const;
export type Accent = keyof typeof ACCENTS;

const rect = (x: number, y: number, w: number, h: number, kind: WidgetKind): LayoutRect => ({ x, y, w, h, kind });

export interface Template {
  id: string;
  name: string;
  description: string;
  accent: Accent;
  layout: LayoutRect[];
}

export const TEMPLATES: Template[] = [
  { id: "blank", name: "Blank", description: "An empty Space.", accent: "grey", layout: [] },
  {
    id: "battery",
    name: "Battery & Charging",
    description: "Compare adapter supply and ECU voltage.",
    accent: "amber",
    layout: [
      rect(0, 0, 3, 3, "value"),
      rect(3, 0, 3, 3, "value"),
      rect(6, 0, 6, 5, "graph"),
      rect(0, 3, 3, 2, "status"),
      rect(3, 3, 3, 2, "status"),
      rect(0, 5, 12, 2, "notes"),
    ],
  },
  {
    id: "engine",
    name: "Engine overview",
    description: "Speed, load, temperatures and throttle.",
    accent: "blue",
    layout: [
      rect(0, 0, 4, 4, "gauge"),
      rect(4, 0, 4, 4, "gauge"),
      rect(8, 0, 4, 2, "value"),
      rect(8, 2, 4, 2, "value"),
      rect(0, 4, 12, 3, "graph"),
    ],
  },
  {
    id: "fuel",
    name: "Fuel & combustion",
    description: "Fuel trims, airflow and O2 sensors.",
    accent: "green",
    layout: [
      rect(0, 0, 6, 4, "graph"),
      rect(6, 0, 6, 4, "graph"),
      rect(0, 4, 3, 2, "value"),
      rect(3, 4, 3, 2, "value"),
      rect(6, 4, 3, 2, "value"),
      rect(9, 4, 3, 2, "value"),
    ],
  },
  {
    id: "troubleshooting",
    name: "Troubleshooting",
    description: "Review codes alongside temperature and notes.",
    accent: "red",
    layout: [rect(0, 0, 7, 5, "codes"), rect(7, 0, 5, 2, "status"), rect(7, 2, 5, 3, "value"), rect(0, 5, 12, 2, "notes")],
  },
  {
    id: "emissions",
    name: "Emissions check",
    description: "Self-tests, codes and how long since they were cleared.",
    accent: "green",
    layout: [rect(0, 0, 5, 3, "vehicle"), rect(5, 0, 7, 4, "list"), rect(0, 3, 5, 6, "readiness"), rect(5, 4, 7, 5, "codes")],
  },
];

// Extra arrangements for generated Spaces, so the library isn't five
// layouts repeated.
const LAYOUTS: LayoutRect[][] = [
  ...TEMPLATES.filter((t) => t.layout.length > 0).map((t) => t.layout),
  [rect(0, 0, 12, 4, "graph"), rect(0, 4, 4, 2, "value"), rect(4, 4, 4, 2, "value"), rect(8, 4, 4, 2, "status")],
  [rect(0, 0, 4, 3, "gauge"), rect(4, 0, 8, 3, "graph"), rect(0, 3, 4, 3, "gauge"), rect(4, 3, 8, 3, "graph")],
  [rect(0, 0, 3, 2, "value"), rect(3, 0, 3, 2, "value"), rect(6, 0, 3, 2, "value"), rect(9, 0, 3, 2, "value"), rect(0, 2, 12, 4, "graph")],
  [rect(0, 0, 6, 6, "codes"), rect(6, 0, 6, 3, "graph"), rect(6, 3, 3, 3, "value"), rect(9, 3, 3, 3, "gauge")],
];

const NAMES = [
  "Battery & Charging",
  "My Golf",
  "Engine overview",
  "Idle stall hunt",
  "Pre-purchase check",
  "Fuel trims",
  "Cold start",
  "Highway cruise",
  "Misfire watch",
  "Cooling system",
  "Turbo boost",
  "O2 sensors",
  "Emissions prep",
  "Track day",
  "Winter battery",
  "Throttle response",
];

const ACCENT_KEYS = Object.keys(ACCENTS) as Accent[];

// A fixed seed, so the same count always gives the same list.
function random(seed: number) {
  return () => {
    seed = (seed * 1664525 + 1013904223) % 2 ** 32;
    return seed / 2 ** 32;
  };
}

export function generateSpaces(count: number): SpaceEntry[] {
  const next = random(67);
  const now = Date.now();
  const spaces: SpaceEntry[] = [];
  for (let i = 0; i < count; i++) {
    const base = NAMES[i % NAMES.length];
    const round = Math.floor(i / NAMES.length);
    const age = Math.floor(next() * 90 * 24 * 3600 * 1000);
    const accent = ACCENT_KEYS[Math.floor(next() * ACCENT_KEYS.length)];
    const layout = LAYOUTS[Math.floor(next() * LAYOUTS.length)];
    // A Space named after a template looks like one.
    const template = TEMPLATES.find((t) => t.name === base);
    spaces.push({
      id: `space-${i + 1}`,
      name: round === 0 ? base : `${base} ${round + 1}`,
      accent: template?.accent ?? accent,
      layout: template?.layout ?? layout,
      // Every fourth of the first few dozen is pinned, enough to show "Show more".
      pinned: i < 40 && i % 4 === 0,
      readOnly: false,
      revision: 1,
      updatedAt: now - age,
      openedAt: now - age - Math.floor(next() * 3600 * 1000),
    });
  }
  return spaces;
}

export const library = createStore({
  spaces: [] as SpaceEntry[],
  /** Deleted in the last 30 days, newest first. */
  trash: [] as TrashEntry[],
  loaded: false,
});

/** Says why a Space command was refused. */
export function reportSpacesError(error: unknown) {
  const message = api.isSpacesError(error) ? error.message : String(error);
  const first = api.isSpacesError(error) ? error.report?.issues.find((issue) => issue.severity === "error") : undefined;
  notify({ key: `spaces-${message}`, kind: "problem", text: message, why: first?.message });
}

/** Reads the library index. Damaged files the backend moved aside are
 *  reported once. */
export async function loadLibrary() {
  try {
    const view = await api.library();
    const trash = [...(view.index.trash ?? [])].sort((a, b) => b.deletedAt.localeCompare(a.deletedAt));
    library.set({ spaces: view.index.spaces.map(toSpaceEntry), trash, loaded: true });
    for (const file of view.quarantined) {
      notify({ key: `space-${file.file}`, kind: "problem", text: `Couldn't read ${file.file}.`, why: `${file.reason}. The file was set aside. Your other Spaces are fine.` });
    }
  } catch (error) {
    library.set({ loaded: true });
    reportSpacesError(error);
  }
}

export function spaceById(id: string | null) {
  return id ? library.get().spaces.find((space) => space.id === id) : undefined;
}

/** Recent, never repeating a pinned Space. */
export function recentSpaces(spaces: SpaceEntry[], limit: number) {
  return spaces
    .filter((space) => !space.pinned)
    .sort((a, b) => b.openedAt - a.openedAt)
    .slice(0, limit);
}

function patch(id: string, change: Partial<SpaceEntry>) {
  library.set(({ spaces }) => ({ spaces: spaces.map((space) => (space.id === id ? { ...space, ...change } : space)) }));
}

export function touchSpace(id: string) {
  patch(id, { openedAt: Date.now() });
  api.markOpened(id).catch(reportSpacesError);
}

/** Makes a Space from a template (or a blank one) and resolves to its id,
 *  or null if it couldn't be made. */
export async function createSpace(templateId = "blank", initial?: Widget[]): Promise<string | null> {
  const template = TEMPLATES.find((t) => t.id === templateId) ?? TEMPLATES[0];
  const name = template.id === "blank" ? "Untitled Space" : template.name;
  try {
    const doc = await api.create(newDocument(name, template.accent, initial ?? templateWidgets(name, template.layout)));
    const entry = toSpaceEntry({
      id: doc.id,
      name: doc.meta.name,
      accent: doc.meta.accent ?? "grey",
      revision: doc.revision ?? 1,
      updatedAt: doc.meta.updatedAt,
      widgetCount: Object.keys(doc.widgets).length,
      layout: doc.layout.items.map((item) => ({ ...item, kind: doc.widgets[item.i]?.kind ?? "unknown" })),
    });
    library.set(({ spaces }) => ({ spaces: [entry, ...spaces] }));
    return doc.id;
  } catch (error) {
    reportSpacesError(error);
    return null;
  }
}

export const widgetCount = (layout: LayoutRect[]) =>
  layout.length === 0 ? "No widgets" : `${layout.length} widget${layout.length === 1 ? "" : "s"}`;

export function relativeTime(time: number) {
  const minutes = Math.round((Date.now() - time) / 60000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.round(hours / 24);
  return days === 1 ? "yesterday" : `${days} days ago`;
}

export function togglePin(id: string) {
  const pinned = !spaceById(id)?.pinned;
  patch(id, { pinned });
  api.setPinned(id, pinned).catch((error) => {
    patch(id, { pinned: !pinned });
    reportSpacesError(error);
  });
}

/** Brings a Space back from the trash. False if it couldn't be. */
export async function restoreSpace({ id, pinned }: { id: string; pinned?: boolean }) {
  try {
    await api.restore(id);
    endDeleted(id);
    // The trash doesn't remember pins.
    if (pinned) await api.setPinned(id, true);
    await loadLibrary();
    return true;
  } catch (error) {
    reportSpacesError(error);
    return false;
  }
}

/** Takes away "moved to the trash" and its Undo, once that's out of date. */
const endDeleted = (id: string) => [`deleted-${id}`, `agent-space-${id}`].forEach(endNotice);

/** Deletes Spaces in the trash for good. */
export async function eraseSpaces(ids: string[]) {
  try {
    await api.erase(ids);
    ids.forEach(endDeleted);
  } catch (error) {
    reportSpacesError(error);
  }
  await loadLibrary();
}

/** Moves a Space to the trash, where it's kept for 30 days. */
export async function deleteSpace(id: string) {
  const before = library.get().spaces;
  library.set({ spaces: before.filter((space) => space.id !== id) });
  try {
    await api.remove(id);
    await loadLibrary();
    return true;
  } catch (error) {
    library.set({ spaces: before });
    reportSpacesError(error);
    return false;
  }
}
