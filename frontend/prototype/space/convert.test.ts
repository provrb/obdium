import { describe, expect, it } from "vitest";
import type { SpaceDocument } from "../../src/spaces/types";
import { newDocument, toDocument, toSpaceEntry, toWidgets } from "./convert";
import { templateWidgets } from "./templates";
import { TEMPLATES } from "../shell/library";

const battery: SpaceDocument = {
  format: "obdium.space",
  formatVersion: 1,
  id: "3f1c2b9e-1d2a-4c3b-9e8f-0a1b2c3d4e5f",
  revision: 4,
  meta: { name: "Battery & Charging", accent: "amber", createdAt: "2026-12-17T10:00:00Z", updatedAt: "2026-12-17T10:05:00Z" },
  layout: {
    columns: 12,
    items: [
      { i: "w1", x: 0, y: 0, w: 3, h: 3 },
      { i: "w2", x: 3, y: 0, w: 9, h: 5 },
      { i: "w3", x: 0, y: 5, w: 12, h: 2 },
      { i: "w4", x: 0, y: 3, w: 3, h: 2 },
    ],
  },
  widgets: {
    w1: { kind: "value", version: 1, bindings: { value: ["adapter.voltage"] }, config: { label: "Adapter supply", precision: 1 } },
    w2: { kind: "graph", version: 1, bindings: { series: ["adapter.voltage", "obd.01.42"] }, config: { window: 300 } },
    w3: { kind: "notes", version: 1, config: { text: "Parked 2 h", shared: true } },
    w4: { kind: "xy-plot", version: 3, bindings: { x: ["obd.01.0C"], y: ["obd.01.04"] }, config: { trail: 20 } },
  },
};

describe("Space document conversion", () => {
  it("reads widgets with their bindings and settings", () => {
    const widgets = toWidgets(battery);
    expect(widgets.map((w) => w.kind)).toEqual(["value", "graph", "notes", "unknown"]);
    expect(widgets[0]).toMatchObject({ id: "w1", x: 0, y: 0, w: 3, h: 3, bindings: ["adapter.voltage"], label: "Adapter supply" });
    expect(widgets[1]).toMatchObject({ bindings: ["adapter.voltage", "obd.01.42"], window: 300 });
    expect(widgets[2]).toMatchObject({ text: "Parked 2 h", shared: true, bindings: [] });
  });

  it("survives a round trip unchanged, including what the screen doesn't edit", () => {
    expect(toDocument(battery, toWidgets(battery))).toEqual(battery);
  });

  it("keeps widget kinds it doesn't know exactly as they came", () => {
    const widgets = toWidgets(battery).map((w) => (w.kind === "unknown" ? { ...w, y: 7 } : w));
    const out = toDocument(battery, widgets);
    expect(out.widgets.w4).toEqual(battery.widgets.w4);
    expect(out.layout.items.find((i) => i.i === "w4")).toEqual({ i: "w4", x: 0, y: 7, w: 3, h: 2 });
  });

  it("keeps each kind's settings", () => {
    const widgets: SpaceDocument["widgets"] = {
      w1: { kind: "gauge", version: 1, bindings: { value: ["obd.01.0C"] }, config: { min: 0, max: 8000, precision: 0 } },
      w2: { kind: "list", version: 1, bindings: { readings: ["obd.01.0C", "obd.01.05"] }, config: { label: "Engine" } },
      w3: { kind: "vehicle", version: 1, config: { vin: false } },
      w4: { kind: "value", version: 1, bindings: { value: ["obd.01.05"] }, config: { extremes: false } },
    };
    const doc = { ...battery, widgets };
    expect(toWidgets(doc).map((w) => w.kind).sort()).toEqual(["gauge", "list", "value", "vehicle"]);
    expect(toDocument(doc, toWidgets(doc)).widgets).toEqual(widgets);
  });

  it("writes edits back, dropping settings that are cleared", () => {
    const widgets = toWidgets(battery);
    widgets[0] = { ...widgets[0], label: undefined, bindings: ["obd.01.42", "adapter.voltage"] };
    widgets[1] = { ...widgets[1], window: 60 };
    widgets[2] = { ...widgets[2], text: "Resting 12.6 V", shared: false };
    const out = toDocument(battery, widgets);
    expect(out.widgets.w1).toEqual({ kind: "value", version: 1, bindings: { value: ["obd.01.42", "adapter.voltage"] }, config: { precision: 1 } });
    expect(out.widgets.w2.config).toEqual({});
    expect(out.widgets.w3.config).toEqual({ text: "Resting 12.6 V" });
  });

  it("builds every template as a document the grid accepts", () => {
    for (const template of TEMPLATES) {
      const doc = newDocument(template.name, template.accent, templateWidgets(template.name, template.layout));
      expect(doc.format).toBe("obdium.space");
      expect(doc.layout.items).toHaveLength(template.layout.length);
      for (const item of doc.layout.items) {
        expect(item.i).toMatch(/^[A-Za-z0-9_-]{1,40}$/);
        expect(item.x + item.w).toBeLessThanOrEqual(12);
      }
      // Template prompts can be edited into personal notes. Keep them private by default.
      for (const widget of Object.values(doc.widgets)) {
        if (widget.kind === "notes" && widget.config?.text) expect(widget.config.shared).not.toBe(true);
      }
    }
  });

  it("reads index entries, treating a never-opened Space as oldest", () => {
    const entry = toSpaceEntry({
      id: battery.id,
      name: "Battery & Charging",
      accent: "amber",
      revision: 4,
      updatedAt: "2026-12-17T10:05:00Z",
      widgetCount: 2,
      layout: [{ x: 0, y: 0, w: 3, h: 3, kind: "value" }, { x: 3, y: 0, w: 9, h: 5, kind: "xy-plot" }],
    });
    expect(entry).toMatchObject({ pinned: false, readOnly: false, openedAt: 0, updatedAt: Date.parse("2026-12-17T10:05:00Z") });
    expect(entry.layout.map((r) => r.kind)).toEqual(["value", "unknown"]);
  });
});
