import { describe, expect, it } from "vitest";
import type { Widget } from "./document";
import { arrange, clampRect, COLUMNS, compact, firstFree, overlaps, rows } from "./grid";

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

  it("floats widgets up into free space", () => {
    const out = compact([w("a", 0, 5, 3, 3), w("b", 3, 9, 3, 2)]);
    expect(out.map((item) => item.y)).toEqual([0, 0]);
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

  it("puts a new widget in the first free spot", () => {
    const items = [w("a", 0, 0, 6, 3), w("b", 6, 0, 3, 3)];
    expect(firstFree(items, { w: 3, h: 3 })).toEqual({ x: 9, y: 0 });
    expect(firstFree(items, { w: 4, h: 3 })).toEqual({ x: 0, y: 3 });
    expect(rows(items)).toBe(3);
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
