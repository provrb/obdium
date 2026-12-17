// The Space grid: 12 columns, 40 px rows, 8 px gaps. Pure functions, so
// they can be tested and mirrored in Rust's validation.
//
// Widgets never overlap. Moving or resizing one pushes whatever it lands
// on downwards, then everything floats up into free space (vertical
// compaction), so a layout never has holes nobody asked for.

import type { WidgetKind } from "../shell/library";
import type { Widget } from "./document";

export const COLUMNS = 12;
export const ROW_HEIGHT = 40;
export const GAP = 8;

export interface Size {
  w: number;
  h: number;
}

export const SIZES: Record<WidgetKind, { min: Size; default: Size }> = {
  value: { min: { w: 2, h: 2 }, default: { w: 3, h: 3 } },
  gauge: { min: { w: 3, h: 3 }, default: { w: 3, h: 4 } },
  graph: { min: { w: 4, h: 3 }, default: { w: 6, h: 5 } },
  status: { min: { w: 2, h: 2 }, default: { w: 3, h: 2 } },
  notes: { min: { w: 3, h: 2 }, default: { w: 6, h: 2 } },
  codes: { min: { w: 4, h: 3 }, default: { w: 6, h: 5 } },
};

export const MAX_HEIGHT = 20;

type Rect = Pick<Widget, "x" | "y" | "w" | "h">;

export const overlaps = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

/** Keeps a rectangle on the grid and within its kind's size limits. */
export function clampRect<T extends Rect & { kind: WidgetKind }>(item: T): T {
  const min = SIZES[item.kind].min;
  const w = Math.max(min.w, Math.min(COLUMNS, Math.round(item.w)));
  const h = Math.max(min.h, Math.min(MAX_HEIGHT, Math.round(item.h)));
  const x = Math.max(0, Math.min(COLUMNS - w, Math.round(item.x)));
  const y = Math.max(0, Math.round(item.y));
  return { ...item, x, y, w, h };
}

/** Floats every widget up as far as it goes, top to bottom. `pinned` stays
 *  where it is (the one being dragged), and the others flow around it. */
export function compact(items: Widget[], pinned?: string): Widget[] {
  const order = items.slice().sort((a, b) => a.y - b.y || a.x - b.x);
  const placed: Widget[] = [];
  const fixed = items.find((item) => item.id === pinned);
  if (fixed) placed.push(fixed);
  for (const item of order) {
    if (item.id === pinned) continue;
    let y = item.y;
    // Up while there's room...
    while (y > 0 && !placed.some((other) => overlaps({ ...item, y: y - 1 }, other))) y--;
    // ...and down past anything still in the way.
    while (placed.some((other) => overlaps({ ...item, y }, other))) y++;
    placed.push({ ...item, y });
  }
  const byId = new Map(placed.map((item) => [item.id, item]));
  return items.map((item) => byId.get(item.id)!);
}

/** The layout with one widget moved or resized to `change`. */
export function arrange(items: Widget[], id: string, change: Partial<Rect>, settle = true): Widget[] {
  const next = items.map((item) => (item.id === id ? clampRect({ ...item, ...change }) : item));
  const moved = next.find((item) => item.id === id)!;
  // Whatever it now covers goes below it first, so compaction keeps the
  // order the user asked for instead of swapping things back.
  const pushed = next.map((item) => (item.id !== id && overlaps(item, moved) ? { ...item, y: moved.y + moved.h } : item));
  const arranged = compact(pushed, id);
  return settle ? compact(arranged) : arranged;
}

/** Where a new widget of this size goes: the first free spot, reading
 *  left to right, top to bottom. */
export function firstFree(items: Widget[], size: Size): { x: number; y: number } {
  for (let y = 0; ; y++) {
    for (let x = 0; x + size.w <= COLUMNS; x++) {
      if (!items.some((item) => overlaps({ x, y, ...size }, item))) return { x, y };
    }
  }
}

export const rows = (items: Widget[]) => items.reduce((most, item) => Math.max(most, item.y + item.h), 0);
