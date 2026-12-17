// A Space's document: its widgets, where each sits on the 12-column grid,
// what each reads and how it's set up. In the app this is the .obdspace
// file, validated in Rust (backend/src/space/). In the prototype it lives in
// memory and is created from the library entry's layout the first time a
// Space is opened; nothing is written to disk.

import { createStore } from "../../src/lib/store";
import { library, type LayoutRect, type SpaceEntry, type WidgetKind } from "../shell/library";

export interface Widget {
  id: string;
  kind: WidgetKind;
  x: number;
  y: number;
  w: number;
  h: number;
  /**
   * What it reads. For a Value or Gauge: candidates in order, the first one
   * the vehicle supports is used. For a Graph: one source per series (up to
   * 4). Status: one status source. Notes and trouble codes: none.
   */
  bindings: string[];
  label?: string;
  /** Notes: plain text, shown as text, never as HTML. */
  text?: string;
  /** Graph: how much history it shows, in seconds. */
  window?: number;
}

export const MAX_SERIES = 4;
export const MAX_WIDGETS = 200;

export const docs = createStore({ bySpace: new Map<string, Widget[]>() });

let nextId = 0;
export const newWidgetId = () => `w${Date.now().toString(36)}${(nextId++).toString(36)}`;

// What a Space's widgets read when it's first opened, by template. Widgets
// beyond these get readings by kind, in turn.
const TEMPLATE_BINDINGS: Record<string, Partial<Widget>[]> = {
  "Battery & Charging": [
    { bindings: ["adapter.voltage"], label: "Adapter supply" },
    { bindings: ["obd.01.42"], label: "ECU voltage" },
    { bindings: ["adapter.voltage", "obd.01.42"], label: "Voltage" },
    { bindings: ["adapter.connection"] },
    { bindings: ["vehicle.engine_running"] },
    { text: "Resting voltage after the car has been parked for 2 hours, before any test. Lights off." },
  ],
  "Engine overview": [
    { bindings: ["obd.01.0C"] },
    { bindings: ["obd.01.05"] },
    { bindings: ["obd.01.04"] },
    { bindings: ["obd.01.11"] },
    { bindings: ["obd.01.0C"], label: "Engine speed" },
  ],
  "Fuel & combustion": [
    { bindings: ["obd.01.06", "obd.01.07"], label: "Fuel trims, bank 1" },
    { bindings: ["obd.01.14"], label: "Oxygen sensor 1" },
    { bindings: ["obd.01.10"] },
    { bindings: ["obd.01.0B"] },
    { bindings: ["obd.01.06"] },
    { bindings: ["obd.01.07"] },
  ],
  Troubleshooting: [
    {},
    { bindings: ["adapter.connection"] },
    { bindings: ["obd.01.05"] },
    { text: "What the customer reported, and when it happens." },
  ],
  "Turbo boost": [
    // Boost if the car has it, manifold pressure if not.
    { bindings: ["obd.01.70", "obd.01.0B"], label: "Boost" },
  ],
};

const BY_KIND: Record<WidgetKind, string[][]> = {
  value: [["obd.01.0C"], ["obd.01.05"], ["obd.01.42"], ["obd.01.04"], ["obd.01.10"], ["obd.01.2F"]],
  gauge: [["obd.01.0C"], ["obd.01.05"], ["obd.01.11"], ["obd.01.0D"]],
  graph: [["obd.01.0C"], ["obd.01.06", "obd.01.07"], ["obd.01.42", "adapter.voltage"], ["obd.01.05", "obd.01.5C"]],
  status: [["adapter.connection"], ["vehicle.engine_running"]],
  notes: [[]],
  codes: [[]],
};

function fromLayout(space: SpaceEntry): Widget[] {
  const base = space.name.replace(/ \d+$/, "");
  const preset = TEMPLATE_BINDINGS[base] ?? [];
  const used: Partial<Record<WidgetKind, number>> = {};
  return space.layout.map((rect, i) => {
    const turn = used[rect.kind] ?? 0;
    used[rect.kind] = turn + 1;
    const pool = BY_KIND[rect.kind];
    const fromPreset = preset[i];
    return {
      id: newWidgetId(),
      ...rect,
      bindings: fromPreset?.bindings ?? pool[turn % pool.length],
      label: fromPreset?.label,
      text: rect.kind === "notes" ? (fromPreset?.text ?? "") : undefined,
      window: rect.kind === "graph" ? 60 : undefined,
    };
  });
}

export function widgetsOf(space: SpaceEntry): Widget[] {
  const saved = docs.get().bySpace.get(space.id);
  if (saved) return saved;
  const created = fromLayout(space);
  docs.set(({ bySpace }) => ({ bySpace: new Map(bySpace).set(space.id, created) }));
  return created;
}

/** Saves a Space's widgets and refreshes its library entry (the preview
 *  rectangles and edit time). Prototype only: kept in memory. */
export function saveWidgets(spaceId: string, widgets: Widget[], touch = true) {
  docs.set(({ bySpace }) => ({ bySpace: new Map(bySpace).set(spaceId, widgets) }));
  const layout: LayoutRect[] = widgets.map(({ x, y, w, h, kind }) => ({ x, y, w, h, kind }));
  library.set(({ spaces }) => ({
    spaces: spaces.map((space) => (space.id === spaceId ? { ...space, layout, updatedAt: touch ? Date.now() : space.updatedAt } : space)),
  }));
}
