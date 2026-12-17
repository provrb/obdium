// The library index the sidebar, palette and library read: one small entry
// per Space, never a Space's document. An entry carries its layout as
// rectangles and widget kinds, enough to draw a preview with no data in it.
// In the prototype the index is generated (a count picked in the viewer).

import { createStore } from "../../src/lib/store";

export type WidgetKind = "value" | "graph" | "gauge" | "status" | "notes" | "codes";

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
  layout: LayoutRect[];
  /** Milliseconds since the epoch. */
  updatedAt: number;
  openedAt: number;
}

export const ACCENTS = {
  grey: "#8f8a96",
  blue: "#5aa2e6",
  green: "#6fcf97",
  amber: "#e0b15a",
  red: "#ec7b72",
  violet: "#a98ae6",
  teal: "#4fc1c0",
  pink: "#e68ac0",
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
  { id: "blank", name: "Blank", description: "An empty Space to build from scratch.", accent: "grey", layout: [] },
  {
    id: "battery",
    name: "Battery & Charging",
    description: "Adapter and ECU voltage, resting and charging checks.",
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
    description: "Speed, load, temperatures and throttle at a glance.",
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
    description: "Fuel trims, airflow and oxygen sensors.",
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
    description: "Trouble codes, freeze frame and readiness together.",
    accent: "red",
    layout: [rect(0, 0, 7, 5, "codes"), rect(7, 0, 5, 2, "status"), rect(7, 2, 5, 3, "value"), rect(0, 5, 12, 2, "notes")],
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
      updatedAt: now - age,
      openedAt: now - age - Math.floor(next() * 3600 * 1000),
    });
  }
  return spaces;
}

export const library = createStore({ spaces: [] as SpaceEntry[] });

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

export function touchSpace(id: string) {
  const now = Date.now();
  library.set(({ spaces }) => ({
    spaces: spaces.map((space) => (space.id === id ? { ...space, openedAt: now } : space)),
  }));
}

let created = 0;

/** Prototype only: adds an entry to the list in memory. Nothing is saved. */
export function createSpace(templateId = "blank"): SpaceEntry {
  const template = TEMPLATES.find((t) => t.id === templateId) ?? TEMPLATES[0];
  const now = Date.now();
  const space: SpaceEntry = {
    id: `new-${++created}`,
    name: template.id === "blank" ? "Untitled Space" : template.name,
    accent: template.accent,
    layout: template.layout,
    pinned: false,
    updatedAt: now,
    openedAt: now,
  };
  library.set(({ spaces }) => ({ spaces: [space, ...spaces] }));
  return space;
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

// Prototype only: these change the list in memory. Nothing is saved.

export function togglePin(id: string) {
  library.set(({ spaces }) => ({
    spaces: spaces.map((space) => (space.id === id ? { ...space, pinned: !space.pinned } : space)),
  }));
}

export function renameSpace(id: string, name: string) {
  const clean = name.trim().slice(0, 80);
  if (!clean) return;
  library.set(({ spaces }) => ({
    spaces: spaces.map((space) => (space.id === id ? { ...space, name: clean, updatedAt: Date.now() } : space)),
  }));
}

export function deleteSpace(id: string) {
  library.set(({ spaces }) => ({ spaces: spaces.filter((space) => space.id !== id) }));
}
