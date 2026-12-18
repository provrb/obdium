import { describe, expect, it } from "vitest";
import type { Widget } from "./document";
import { arrange, besides, clampRect, COLUMNS, firstFree, overlaps, place, rows } from "./grid";

const w = (id: string, x: number, y: number, width: number, height: number, kind: Widget["kind"] = "value"): Widget => ({
  id,
  kind,
  x,
  y,
  w: width,
  h: height,
  bindings: [],
});

function noOverlaps(items: Widget[]) {
  for (const a of items) for (const b of items) if (a !== b) expect(overlaps(a, b), `${a.id} overlaps ${b.id}`).toBe(false);
}

describe("grid", () => {
  it("keeps widgets on the grid and above their minimum size", () => {
    expect(clampRect(w("a", 11, -2, 3, 1))).toMatchObject({ x: 9, y: 0, w: 3, h: 2 });
    expect(clampRect(w("g", 0, 0, 1, 1, "graph"))).toMatchObject({ w: 4, h: 3 });
    expect(clampRect(w("a", 0, 0, 40, 99))).toMatchObject({ w: COLUMNS, h: 20 });
  });

  it("leaves a dropped widget exactly where it was dropped", () => {
    const out = arrange([w("a", 0, 0, 3, 3), w("b", 3, 0, 3, 3)], "b", { x: 6, y: 7 });
    expect(out.find((item) => item.id === "b")).toMatchObject({ x: 6, y: 7 });
    // Nothing else moves to fill the space it left.
    expect(out.find((item) => item.id === "a")).toMatchObject({ x: 0, y: 0 });
  });

  it("pushes what a moved widget lands on below it, and never overlaps", () => {
    const start = [w("a", 0, 0, 3, 3), w("b", 3, 0, 3, 3), w("c", 0, 3, 6, 2)];
    const out = arrange(start, "c", { y: 0 });
    expect(out.find((item) => item.id === "c")).toMatchObject({ x: 0, y: 0 });
    expect(out.find((item) => item.id === "a")!.y).toBe(2);
    expect(out.find((item) => item.id === "b")!.y).toBe(2);
    noOverlaps(out);
  });

  it("resizing pushes neighbours down", () => {
    const out = arrange([w("a", 0, 0, 3, 3), w("b", 3, 0, 3, 3)], "a", { w: 5 });
    expect(out.find((item) => item.id === "a")).toMatchObject({ w: 5 });
    noOverlaps(out);
  });

  it("puts a copy beside the original, or below when its row is full", () => {
    const items = [w("a", 0, 0, 3, 3), w("b", 6, 0, 6, 3)];
    expect(besides(items, items[0])).toEqual({ x: 3, y: 0 });
    const full = [w("a", 0, 0, 6, 3), w("b", 6, 0, 6, 3), w("c", 0, 3, 3, 2)];
    expect(besides(full, full[0])).toEqual({ x: 3, y: 3 });
  });

  it("finds room for a copy of a widget without hanging", () => {
    // The copy of a widget used to be placed using its own position as the
    // size, so every spot looked taken and the search never ended.
    const items = [w("a", 2, 4, 3, 3)];
    expect(firstFree(items, items[0])).toEqual({ x: 0, y: 0 });
    expect(besides(items, items[0])).toEqual({ x: 5, y: 4 });
  });

  it("puts a new widget in the first free spot", () => {
    const items = [w("a", 0, 0, 6, 3), w("b", 6, 0, 3, 3)];
    expect(firstFree(items, { w: 3, h: 3 })).toEqual({ x: 9, y: 0 });
    expect(firstFree(items, { w: 4, h: 3 })).toEqual({ x: 0, y: 3 });
    expect(rows(items)).toBe(3);
  });

  it("lands one row down when the centre touches the bottom edge of the left card", () => {
    const items = [w("rpm", 0, 0, 3, 2), w("speed", 3, 0, 3, 2)];
    const out = place(items, "speed", { x: 0, y: 1 });
    expect(out[1]).toMatchObject({ x: 0, y: 1 });
    expect(out[0]).toMatchObject({ x: 3, y: 0 });
    noOverlaps(out);
  });

  it("uses a nearby free row when an offset drop cannot fit a swap", () => {
    const items = [w("rpm", 0, 0, 3, 2), w("speed", 3, 0, 3, 2)];
    const out = place(items, "speed", { x: 1, y: 1 });
    expect(out[1]).toMatchObject({ x: 1, y: 2 });
    expect(out[0]).toEqual(items[0]);
  });

  it("does not displace a row on a glancing overlap", () => {
    const items = [w("a", 0, 0, 3, 2), w("b", 3, 0, 3, 2), w("c", 3, 2, 3, 2)];
    expect(place(items, "a", { x: 1, y: 0 })).toEqual(items);
    expect(place(items, "a", { x: 2, y: 0 }).map(item => item.x)).toEqual([3, 0, 3]);
  });

  it("keeps unrelated widgets in place when a larger swap cannot fit", () => {
    const items = [w("a", 0, 0, 3, 2), w("b", 3, 0, 3, 2), w("c", 0, 2, 6, 4)];
    expect(place(items, "a", { x: 0, y: 2 })).toEqual(items);
  });

  it("swaps neighbours in a row when one is dropped on the other", () => {
    const items = [w("a", 0, 0, 3, 3), w("b", 3, 0, 6, 3), w("c", 0, 3, 3, 2)];
    const out = place(items, "a", { x: 5, y: 0 });
    expect(out.find((item) => item.id === "b")).toMatchObject({ x: 0, y: 0 });
    expect(out.find((item) => item.id === "a")).toMatchObject({ x: 6, y: 0 });
    expect(out.find((item) => item.id === "c")).toMatchObject({ x: 0, y: 3 });
    noOverlaps(out);
  });

  it("trades places with a widget elsewhere", () => {
    const items = [w("a", 0, 0, 3, 3), w("b", 6, 5, 3, 3)];
    const out = place(items, "a", { x: 6, y: 5 });
    expect(out.find((item) => item.id === "a")).toMatchObject({ x: 6, y: 5 });
    expect(out.find((item) => item.id === "b")).toMatchObject({ x: 0, y: 0 });
  });

  it("drops on free space exactly where it's let go", () => {
    const items = [w("a", 0, 0, 3, 3), w("b", 3, 0, 3, 3)];
    expect(place(items, "a", { x: 8, y: 6 }).find((item) => item.id === "a")).toMatchObject({ x: 8, y: 6 });
  });

  it("stays overlap-free through many random drops", () => {
    let seed = 11;
    const random = () => ((seed = (seed * 1664525 + 1013904223) % 2 ** 32) / 2 ** 32);
    let items = Array.from({ length: 10 }, (_, i) => w(`w${i}`, (i % 3) * 4, Math.floor(i / 3) * 3, 2 + (i % 3), 2 + (i % 2)));
    for (let step = 0; step < 400; step++) {
      const target = items[Math.floor(random() * items.length)];
      items = place(items, target.id, { x: Math.floor(random() * 12), y: Math.floor(random() * 12) });
      noOverlaps(items);
    }
  });

  it("stays overlap-free through many random moves", () => {
    let seed = 7;
    const random = () => ((seed = (seed * 1664525 + 1013904223) % 2 ** 32) / 2 ** 32);
    let items = Array.from({ length: 12 }, (_, i) => w(`w${i}`, (i % 4) * 3, Math.floor(i / 4) * 3, 3, 3));
    for (let step = 0; step < 300; step++) {
      const target = items[Math.floor(random() * items.length)];
      const change =
        random() < 0.5
          ? { x: Math.floor(random() * 12), y: Math.floor(random() * 10) }
          : { w: 2 + Math.floor(random() * 6), h: 2 + Math.floor(random() * 4) };
      items = arrange(items, target.id, change);
      noOverlaps(items);
      for (const item of items) expect(item.x + item.w).toBeLessThanOrEqual(COLUMNS);
    }
  });
});
