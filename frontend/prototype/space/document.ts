// A Space's document: its widgets, where each sits on the 12-column grid,
// what each reads and how it's set up. It's the .obdspace file, loaded and
// saved through the backend's Space commands (src/spaces/api.ts), which
// validate it in Rust. In the prototype the mock backend answers those
// commands from memory.

import { useEffect } from "react";
import { createStore, useStore } from "../../src/lib/store";
import * as api from "../../src/spaces/api";
import type { SpaceDocument, WidgetDoc } from "../../src/spaces/types";
import { notify } from "../../src/state/notifications";
import { library, reportSpacesError, type WidgetKind } from "../shell/library";
import { toDocument, toSpaceEntry, toWidgets } from "./convert";

export { newWidgetId } from "./templates";

export interface Widget {
  id: string;
  kind: WidgetKind;
  x: number;
  y: number;
  w: number;
  h: number;
  /**
   * What it reads. For a Value, Gauge or Bar: candidates in order, the first one
   * the vehicle supports is used. For a Graph: one source per series (up to
   * 4). Readings list: one per row. Status: one status source. The rest: none.
   */
  bindings: string[];
  label?: string;
  /** Notes: plain text, shown as text, never as HTML. */
  text?: string;
  /** Notes: included when the Space is exported. Private by default. */
  shared?: boolean;
  /** Graph: how much history it shows, in seconds. */
  window?: number;
  /** Value, Gauge, Bar: decimal places. Unset: as fine as the reading is. */
  precision?: number;
  /** Gauge, Bar: the ends, in the reading's standard unit. Unset: its
   *  usual range. */
  min?: number;
  max?: number;
  /** Value: whether the lowest and highest show. */
  extremes?: boolean;
  /** Vehicle: whether the VIN shows. Only this choice is saved. */
  vin?: boolean;
  /** The document entry it was read from, so saving keeps what this screen
   *  doesn't edit. */
  raw?: WidgetDoc;
}

export const MAX_SERIES = 4;
/** Rows in a Readings list. */
export const MAX_ROWS = 12;
export const MAX_WIDGETS = 200;

export type Loaded =
  | { status: "loading" }
  | { status: "ready"; doc: SpaceDocument; widgets: Widget[]; readOnly: boolean }
  | { status: "error"; message: string };

export const docs = createStore({ bySpace: new Map<string, Loaded>() });

function put(id: string, loaded: Loaded | null) {
  docs.set(({ bySpace }) => {
    const next = new Map(bySpace);
    if (loaded) next.set(id, loaded);
    else next.delete(id);
    return { bySpace: next };
  });
}

function ready(doc: SpaceDocument, readOnly: boolean): Loaded {
  return { status: "ready", doc, widgets: toWidgets(doc), readOnly };
}

/** Puts a saved document's name, layout and times into its library entry. */
function refreshEntry(doc: SpaceDocument) {
  library.set(({ spaces }) => ({
    spaces: spaces.map((space) => {
      if (space.id !== doc.id) return space;
      const fresh = toSpaceEntry({
        id: doc.id,
        name: doc.meta.name,
        accent: doc.meta.accent ?? "grey",
        revision: doc.revision ?? 0,
        updatedAt: doc.meta.updatedAt,
        widgetCount: Object.keys(doc.widgets).length,
        layout: doc.layout.items.map((item) => ({ ...item, kind: doc.widgets[item.i]?.kind ?? "unknown" })),
      });
      return { ...fresh, pinned: space.pinned, openedAt: space.openedAt, readOnly: space.readOnly };
    }),
  }));
}

/** Takes in a version saved elsewhere, without going back to "loading". */
export async function refreshDocument(id: string) {
  if (docs.get().bySpace.get(id)?.status !== "ready" || writes.has(id)) return;
  try {
    const loaded = await api.load(id);
    if (!writes.has(id)) put(id, ready(loaded.doc, loaded.readOnly));
  } catch (error) {
    reportSpacesError(error);
  }
}

export async function loadDocument(id: string) {
  put(id, { status: "loading" });
  try {
    const loaded = await api.load(id);
    put(id, ready(loaded.doc, loaded.readOnly));
    if (loaded.migratedFrom !== null) {
      notify({ key: `old-${id}`, kind: "done", text: `${loaded.doc.meta.name} was made in an older OBDium.`, why: "It's converted the next time you save it." });
    }
  } catch (error) {
    put(id, { status: "error", message: api.isSpacesError(error) ? error.message : String(error) });
  }
}

/** The open Space's document, loading it the first time it's asked for. */
export function useSpaceDocument(id: string | null): Loaded | undefined {
  const loaded = useStore(docs, (s) => (id ? s.bySpace.get(id) : undefined));
  useEffect(() => {
    if (id && !docs.get().bySpace.has(id)) void loadDocument(id);
  }, [id]);
  return loaded;
}

/**
 * Saves a Space's widgets. The screen shows them at once; if the save is
 * refused they're put back and the reason is shown.
 *
 * A save names the revision it was made from, so if the Space changed
 * elsewhere since it was opened (another window, an agent), nothing
 * is overwritten: the Space is reloaded instead.
 */
type SaveResult = "saved" | "reloaded" | "failed";
const writes = new Map<string, Promise<SaveResult>>();

// Publish immediately, then drain changes in revision order. Rapid changes
// during an in-flight write only need one additional save of the latest state.
export function saveWidgets(spaceId: string, widgets: Widget[]): Promise<SaveResult> {
  const current = docs.get().bySpace.get(spaceId);
  if (current?.status !== "ready" || current.readOnly) return Promise.resolve("failed");
  put(spaceId, { ...current, widgets });
  const pending = writes.get(spaceId);
  if (pending) return pending;
  const write = flushWidgets(spaceId).finally(() => writes.delete(spaceId));
  writes.set(spaceId, write);
  return write;
}

async function flushWidgets(spaceId: string): Promise<SaveResult> {
  const current = docs.get().bySpace.get(spaceId);
  if (current?.status !== "ready" || current.readOnly) return "failed";
  const next = toDocument(current.doc, current.widgets);
  try {
    const saved = await api.save(next, current.doc.revision ?? 0);
    const latest = docs.get().bySpace.get(spaceId);
    refreshEntry(saved);
    if (latest?.status === "ready" && latest.widgets !== current.widgets) {
      put(spaceId, { ...latest, doc: saved });
      return flushWidgets(spaceId);
    }
    put(spaceId, ready(saved, false));
    return "saved";
  } catch (error) {
    if (api.isSpacesError(error) && error.code === "conflict") {
      notify({ key: `conflict-${spaceId}`, kind: "problem", text: `Your last change to ${current.doc.meta.name} wasn't saved.`, why: "The Space was changed elsewhere. This is the latest version." });
      await loadDocument(spaceId);
      return "reloaded";
    }
    put(spaceId, ready(current.doc, false));
    reportSpacesError(error);
    return "failed";
  }
}

/** Renames a Space: a change to its document like any other. */
export async function renameSpace(id: string, name: string) {
  if (writes.has(id) && await writes.get(id) !== "saved") return;
  const clean = name.trim().slice(0, 80);
  if (!clean) return;
  try {
    const open = docs.get().bySpace.get(id);
    const doc = open?.status === "ready" ? open.doc : (await api.load(id)).doc;
    const saved = await api.save({ ...doc, meta: { ...doc.meta, name: clean } }, doc.revision ?? 0);
    if (open?.status === "ready") put(id, ready(saved, false));
    refreshEntry(saved);
  } catch (error) {
    reportSpacesError(error);
  }
}

/** Forgets a Space's loaded document (after it's deleted). */
export const forgetDocument = (id: string) => put(id, null);
