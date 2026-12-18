// What a new Space's widgets read, by template. Used when a Space is made
// from a template, and by the mock backend to fill in the prototype's
// generated library. Widgets beyond a template's list get readings by
// kind, in turn.

import type { LayoutRect, WidgetKind } from "../shell/library";
import type { Widget } from "./document";

let nextId = 0;
/** Letters, digits and dashes, as the document format requires. */
export const newWidgetId = () => `w${Date.now().toString(36)}${(nextId++).toString(36)}`;

const TEMPLATE_BINDINGS: Record<string, Partial<Widget>[]> = {
  "Battery & Charging": [
    { bindings: ["adapter.voltage"], label: "Adapter supply" },
    { bindings: ["obd.01.42"], label: "ECU voltage" },
    { bindings: ["adapter.voltage", "obd.01.42"], label: "Voltage" },
    { bindings: ["adapter.connection"] },
    { bindings: ["vehicle.engine_running"] },
    { text: "Compare readings before and after starting. Sampling can miss short dips during cranking. Voltage alone cannot establish battery health." },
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
  "Emissions check": [
    {},
    { bindings: ["obd.01.31", "obd.01.4E", "obd.01.30", "obd.01.21"], label: "Since codes were cleared" },
    {},
    {},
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
  bar: [["obd.01.11"], ["obd.01.04"], ["obd.01.2F"], ["obd.01.05"]],
  list: [["obd.01.0C", "obd.01.05", "obd.01.04", "obd.01.42", "obd.01.0F"]],
  status: [["adapter.connection"], ["vehicle.engine_running"]],
  notes: [[]],
  codes: [[]],
  readiness: [[]],
  vehicle: [[]],
  tires: [[]],
  unknown: [[]],
};

/** Widgets for a template's layout. A name ending in a number ("Cold start
 *  3") reads like the template it's named after. */
export function templateWidgets(name: string, layout: LayoutRect[]): Widget[] {
  const preset = TEMPLATE_BINDINGS[name.replace(/ \d+$/, "")] ?? [];
  const used: Partial<Record<WidgetKind, number>> = {};
  return layout.map((rect, i) => {
    const turn = used[rect.kind] ?? 0;
    used[rect.kind] = turn + 1;
    const pool = BY_KIND[rect.kind];
    const fromPreset = preset[i];
    return {
      id: newWidgetId(),
      ...rect,
      bindings: fromPreset?.bindings ?? pool[turn % pool.length],
      label: fromPreset?.label,
      // Personal edits to these prompts stay private by default.
      text: rect.kind === "notes" ? (fromPreset?.text ?? "") : undefined,
      shared: undefined,
      window: rect.kind === "graph" ? 60 : undefined,
    };
  });
}
