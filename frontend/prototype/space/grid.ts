// The Space grid: 12 columns, 40 px rows, 8 px gaps. Pure functions, so
// they can be tested and mirrored in Rust's validation.
//
// Moves swap compatible slots or land on free cells. Resizes push
// collisions down. Neither operation compacts intentional empty space.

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
  value: { min: { w: 2, h: 2 }, default: { w: 3, h: 2 } },
  gauge: { min: { w: 3, h: 3 }, default: { w: 3, h: 4 } },
  graph: { min: { w: 4, h: 3 }, default: { w: 6, h: 5 } },
  bar: { min: { w: 3, h: 2 }, default: { w: 4, h: 2 } },
  list: { min: { w: 3, h: 3 }, default: { w: 4, h: 5 } },
  status: { min: { w: 2, h: 2 }, default: { w: 3, h: 2 } },
  notes: { min: { w: 3, h: 2 }, default: { w: 6, h: 2 } },
  codes: { min: { w: 4, h: 3 }, default: { w: 6, h: 5 } },
  readiness: { min: { w: 4, h: 3 }, default: { w: 5, h: 6 } },
  tires: { min: { w: 3, h: 4 }, default: { w: 4, h: 6 } },
  vehicle: { min: { w: 3, h: 2 }, default: { w: 4, h: 3 } },
  // Made by a newer OBDium: any size it was saved at is kept.
  unknown: { min: { w: 1, h: 1 }, default: { w: 3, h: 2 } },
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

/** The layout with one widget moved or resized to `change`. It goes
 *  exactly there. Whatever it now covers moves down just far enough, and
 *  so does anything those land on; nothing else moves. */
export function arrange(items: Widget[], id: string, change: Partial<Rect>): Widget[] {
  const target = items.find((item) => item.id === id);
  if (!target) return items;
  const moved = clampRect({ ...target, ...change });
  const placed: Widget[] = [moved];
  const others = items.filter((item) => item.id !== id).sort((a, b) => a.y - b.y || a.x - b.x);
  for (const item of others) {
    let y = item.y;
    for (let blocker = placed.find((p) => overlaps({ ...item, y }, p)); blocker; blocker = placed.find((p) => overlaps({ ...item, y }, p))) {
      y = blocker.y + blocker.h;
    }
    placed.push(y === item.y ? item : { ...item, y });
  }
  const byId = new Map(placed.map((item) => [item.id, item]));
  return items.map((item) => byId.get(item.id)!);
}

/** Find the closest open slot without shifting unrelated widgets. At each
 *  column the closest valid row is the requested row or a blocker edge. */
function nearestOpen(items: Widget[], dragged: Widget, moved: Widget, pitch: number) {
  const distance = (x: number, y: number) =>
    ((x - moved.x) * pitch) ** 2 + ((y - moved.y) * (ROW_HEIGHT + GAP)) ** 2;
  let best = dragged;
  let score = distance(best.x, best.y);
  for (let x = 0; x <= COLUMNS - moved.w; x++) {
    if (distance(x, moved.y) >= score) continue;
    const blockers = items.filter(w => w !== dragged && w.x < x + moved.w && w.x + w.w > x);
    for (const direction of [1, -1]) {
      let y = moved.y;
      while (y >= 0 && distance(x, y) < score) {
        const hit = blockers.find(w => y < w.y + w.h && y + moved.h > w.y);
        if (!hit) {
          best = { ...moved, x, y };
          score = distance(x, y);
          break;
        }
        y = direction > 0 ? hit.y + hit.h : hit.y - moved.h;
      }
    }
  }
  return best === dragged ? items : items.map(item => item === dragged ? best : item);
}

/** Prefer the snapped rectangle, then a compatible swap or nearby free slot. */
export function place(items: Widget[], id: string, to: { x: number; y: number }, pitch = ROW_HEIGHT + GAP): Widget[] {
  const dragged = items.find((item) => item.id === id);
  if (!dragged) return items;
  const moved = clampRect({ ...dragged, ...to });
  const cx = moved.x + moved.w / 2;
  const cy = moved.y + moved.h / 2;
  const under = items.find((item) => item.id !== id && cx >= item.x && cx < item.x + item.w && cy >= item.y && cy < item.y + item.h);
  const hits = items.filter(item => item !== dragged && overlaps(moved, item));
  if (!hits.length) return items.map(item => item === dragged ? moved : item);

  // An offset card can straddle an edge with its centre outside the
  // neighbour. Keep the requested position if the neighbour fits the
  // vacated slot without colliding with the moving card or a third card.
  if (hits.length === 1 && !overlaps(dragged, moved)) {
    const hit = hits[0];
    const replacement = { ...hit, x: dragged.x, y: dragged.y };
    if (replacement.x + replacement.w <= COLUMNS && !overlaps(replacement, moved) &&
        !items.some(item => item !== dragged && item !== hit && overlaps(item, replacement))) {
      return items.map(item => item === dragged ? moved : item === hit ? replacement : item);
    }
  }
  if (!under) return nearestOpen(items, dragged, moved, pitch);

  let a: Widget;
  let b: Widget;
  const sameRow = dragged.y === under.y && dragged.h === under.h;
  const sameColumn = dragged.x === under.x && dragged.w === under.w;
  if (sameRow && (dragged.x + dragged.w === under.x || under.x + under.w === dragged.x)) {
    // Neighbours in a row: swap order, keeping the pair where it was.
    const left = Math.min(dragged.x, under.x);
    if (dragged.x < under.x) {
      b = { ...under, x: left };
      a = { ...dragged, x: left + under.w };
    } else {
      a = { ...dragged, x: left };
      b = { ...under, x: left + dragged.w };
    }
  } else if (sameColumn && (dragged.y + dragged.h === under.y || under.y + under.h === dragged.y)) {
    const top = Math.min(dragged.y, under.y);
    if (dragged.y < under.y) {
      b = { ...under, y: top };
      a = { ...dragged, y: top + under.h };
    } else {
      a = { ...dragged, y: top };
      b = { ...under, y: top + dragged.h };
    }
  } else {
    // Only trade distant slots when both fit without moving a third widget.
    a = clampRect({ ...dragged, x: under.x, y: under.y });
    b = clampRect({ ...under, x: dragged.x, y: dragged.y });
    if (overlaps(a, b) || items.some(item => item !== dragged && item !== under && (overlaps(a, item) || overlaps(b, item)))) {
      return nearestOpen(items, dragged, moved, pitch);
    }
  }
  return items.map((item) => (item.id === id ? a : item.id === under.id ? b : item));
}

/** Where a new widget of this size goes: the first free spot reading left
 *  to right, top to bottom, from row `fromY`. */
export function firstFree(items: Rect[], size: Size, fromY = 0): { x: number; y: number } {
  const w = Math.min(COLUMNS, size.w);
  const bottom = items.reduce((most, item) => Math.max(most, item.y + item.h), 0);
  // There is always room below everything, so this ends by then.
  for (let y = Math.max(0, fromY); y <= bottom; y++) {
    for (let x = 0; x + w <= COLUMNS; x++) {
      if (!items.some((item) => overlaps({ w, h: size.h, x, y }, item))) return { x, y };
    }
  }
  return { x: 0, y: bottom };
}

/** Where a copy of `rect` goes: beside it if there's room on its row,
 *  otherwise the next free spot after it. */
export function besides(items: Rect[], rect: Rect): { x: number; y: number } {
  const size = { w: rect.w, h: rect.h };
  for (const x of [rect.x + rect.w, rect.x - rect.w]) {
    if (x >= 0 && x + rect.w <= COLUMNS && !items.some((item) => overlaps({ ...size, x, y: rect.y }, item))) return { x, y: rect.y };
  }
  return firstFree(items, size, rect.y);
}

/** Columns when the Space is too narrow for twelve. */
export const NARROW_COLUMNS = 2;
/** Canvas width, in pixels, under which it shows the narrow layout. */
export const NARROW = 600;

/** The same widgets in two columns, in reading order. Anything up to a third
 *  of the grid wide takes one, the rest take both. Only for showing: the
 *  saved layout stays as it is. */
export function reflow<T extends Rect>(items: T[]): T[] {
  const order = [...items].sort((a, b) => a.y - b.y || a.x - b.x);
  const placed = new Map<T, T>();
  let y = 0;
  for (let i = 0; i < order.length; i++) {
    const item = order[i];
    const next = order[i + 1];
    const pair = item.w <= COLUMNS / 3 && next && next.w <= COLUMNS / 3;
    const h = pair ? Math.max(item.h, next.h) : item.h;
    placed.set(item, { ...item, x: 0, y, w: pair ? 1 : NARROW_COLUMNS, h });
    if (pair) {
      placed.set(next, { ...next, x: 1, y, w: 1, h });
      i++;
    }
    y += h;
  }
  return items.map((item) => placed.get(item)!);
}

export const rows = (items: Rect[]) => items.reduce((most, item) => Math.max(most, item.y + item.h), 0);
