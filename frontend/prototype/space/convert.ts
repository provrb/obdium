// Converts between a saved Space (the .obdspace document, validated in
// Rust: backend/src/space) and the flat widget list the Space screen edits.
//
// Nothing is lost on a round trip: each widget keeps the document entry it
// came from, and saving starts from that entry, so settings this screen
// doesn't edit (a Value's precision, say) and widget kinds this version
// doesn't know survive being opened and saved.

import type { IndexEntry, IndexRect, LayoutItem, SpaceDocument, WidgetDoc } from "../../src/spaces/types";
import type { Accent, LayoutRect, SpaceEntry, WidgetKind } from "../shell/library";
import type { Widget } from "./document";

export const FORMAT = "obdium.space";
export const FORMAT_VERSION = 1;

const KNOWN: WidgetKind[] = ["value", "graph", "gauge", "bar", "list", "status", "codes", "readiness", "vehicle", "tires", "notes"];
const kindOf = (kind: string): WidgetKind => (KNOWN.includes(kind as WidgetKind) ? (kind as WidgetKind) : "unknown");

/** The binding slot each kind reads, as in the Rust widget catalog. */
const SLOT: Partial<Record<WidgetKind, string>> = {
  value: "value",
  gauge: "value",
  bar: "value",
  list: "readings",
  status: "value",
  graph: "series",
  codes: "codes",
  readiness: "monitors",
};

const text = (value: unknown) => (typeof value === "string" ? value : undefined);
const number = (value: unknown) => (typeof value === "number" ? value : undefined);

const DECIMALS: WidgetKind[] = ["value", "gauge", "bar"];
const RANGED: WidgetKind[] = ["gauge", "bar"];

export function toWidgets(doc: SpaceDocument): Widget[] {
  return doc.layout.items.flatMap((item) => {
    const entry = doc.widgets[item.i];
    if (!entry) return [];
    const kind = kindOf(entry.kind);
    const config = entry.config ?? {};
    const slot = SLOT[kind];
    const widget: Widget = {
      id: item.i,
      kind,
      x: item.x,
      y: item.y,
      w: item.w,
      h: item.h,
      bindings: slot ? [...(entry.bindings?.[slot] ?? [])] : [],
      label: text(config.label),
      raw: entry,
    };
    if (kind === "notes") {
      widget.text = text(config.text) ?? "";
      widget.shared = config.shared === true;
    }
    if (DECIMALS.includes(kind)) widget.precision = number(config.precision);
    if (RANGED.includes(kind)) {
      widget.min = number(config.min);
      widget.max = number(config.max);
    }
    if (kind === "value") widget.extremes = config.extremes !== false;
    if (kind === "vehicle") widget.vin = config.vin !== false;
    if (kind === "graph") widget.window = typeof config.window === "number" ? config.window : 60;
    return [widget];
  });
}

function toEntry(widget: Widget): WidgetDoc {
  // A kind this version doesn't know goes back exactly as it came.
  if (widget.kind === "unknown" && widget.raw) return widget.raw;

  const config: Record<string, unknown> = { ...(widget.raw?.config ?? {}) };
  const set = (key: string, value: unknown) => {
    if (value === undefined) delete config[key];
    else config[key] = value;
  };
  set("label", widget.label?.trim() || undefined);
  if (widget.kind === "notes") {
    set("text", widget.text ?? "");
    set("shared", widget.shared ? true : undefined);
  }
  if (DECIMALS.includes(widget.kind)) set("precision", widget.precision);
  if (RANGED.includes(widget.kind)) {
    set("min", widget.min);
    set("max", widget.max);
  }
  if (widget.kind === "value") set("extremes", widget.extremes === false ? false : undefined);
  if (widget.kind === "vehicle") set("vin", widget.vin === false ? false : undefined);
  if (widget.kind === "graph") set("window", widget.window === 60 ? undefined : widget.window);

  const slot = SLOT[widget.kind];
  const bindings = slot && widget.bindings.length > 0 ? { [slot]: [...widget.bindings] } : {};
  const entry: WidgetDoc = { kind: widget.kind, version: widget.raw?.version ?? 1, bindings, config };
  // Nothing to bind: leave the field out, as the file had it.
  if (Object.keys(bindings).length === 0 && !widget.raw?.bindings) delete entry.bindings;
  return entry;
}

/** The document with these widgets in it. Revision and times are the
 *  store's to set; this keeps the ones it was given. */
export function toDocument(base: SpaceDocument, widgets: Widget[]): SpaceDocument {
  const items: LayoutItem[] = widgets.map(({ id, x, y, w, h }) => ({ i: id, x, y, w, h }));
  const entries: Record<string, WidgetDoc> = {};
  for (const widget of widgets) entries[widget.id] = toEntry(widget);
  return { ...base, layout: { columns: 12, items }, widgets: entries };
}

/** A new document, before the store gives it an id and its times. */
export function newDocument(name: string, accent: Accent, widgets: Widget[]): SpaceDocument {
  const now = new Date().toISOString().replace(/\.\d+Z$/, "Z");
  const base: SpaceDocument = {
    format: FORMAT,
    formatVersion: FORMAT_VERSION,
    id: "",
    revision: 0,
    meta: { name, accent, createdAt: now, updatedAt: now },
    layout: { columns: 12, items: [] },
    widgets: {},
  };
  return toDocument(base, widgets);
}

const rect = (r: IndexRect): LayoutRect => ({ x: r.x, y: r.y, w: r.w, h: r.h, kind: kindOf(r.kind) });

/** A library index entry as the sidebar, palette and library read it. */
export function toSpaceEntry(entry: IndexEntry): SpaceEntry {
  const updatedAt = Date.parse(entry.updatedAt);
  return {
    id: entry.id,
    name: entry.name,
    accent: entry.accent,
    pinned: entry.pinned === true,
    readOnly: entry.readOnly === true,
    revision: entry.revision,
    layout: entry.layout.map(rect),
    updatedAt,
    openedAt: entry.openedAt ? Date.parse(entry.openedAt) : 0,
  };
}
