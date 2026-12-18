import { describe, expect, it } from "vitest";
import rust from "../../../backend/src/space/widgets.rs?raw";
import { COLUMNS, overlaps, reflow, SIZES } from "./grid";

// Rust decides what a Space may hold (backend/src/space/widgets.rs). A kind
// or smallest size that differs here would be refused when it's saved.
const specs = [...rust.matchAll(/kind: "(\w+)",[\s\S]*?min: \((\d+), (\d+)\)/g)].map(([, kind, w, h]) => ({ kind, w: Number(w), h: Number(h) }));

describe("widget catalog", () => {
  it("has the same kinds and smallest sizes as the backend", () => {
    const here = Object.entries(SIZES).filter(([kind]) => kind !== "unknown").map(([kind, { min }]) => ({ kind, ...min }));
    const byKind = (a: { kind: string }, b: { kind: string }) => a.kind.localeCompare(b.kind);
    expect(here.sort(byKind)).toEqual(specs.sort(byKind));
  });

  it("starts every kind at a size that fits", () => {
    for (const { min, default: size } of Object.values(SIZES)) {
      expect(size.w).toBeGreaterThanOrEqual(min.w);
      expect(size.h).toBeGreaterThanOrEqual(min.h);
      expect(size.w).toBeLessThanOrEqual(COLUMNS);
    }
  });
});

describe("the narrow layout", () => {
  const battery = [
    { x: 0, y: 0, w: 3, h: 3 },
    { x: 3, y: 0, w: 3, h: 3 },
    { x: 6, y: 0, w: 6, h: 5 },
    { x: 0, y: 3, w: 3, h: 2 },
    { x: 3, y: 3, w: 3, h: 2 },
    { x: 0, y: 5, w: 12, h: 2 },
  ];

  it("pairs small widgets and gives wide ones the whole row", () => {
    expect(reflow(battery)).toEqual([
      { x: 0, y: 0, w: 1, h: 3 },
      { x: 1, y: 0, w: 1, h: 3 },
      { x: 0, y: 3, w: 2, h: 5 },
      { x: 0, y: 8, w: 1, h: 2 },
      { x: 1, y: 8, w: 1, h: 2 },
      { x: 0, y: 10, w: 2, h: 2 },
    ]);
  });

  it("never overlaps, and leaves no half row empty", () => {
    const out = reflow([{ x: 0, y: 0, w: 4, h: 4 }, { x: 4, y: 0, w: 4, h: 3 }, { x: 8, y: 0, w: 4, h: 4 }]);
    out.forEach((a, i) => out.slice(i + 1).forEach((b) => expect(overlaps(a, b)).toBe(false)));
    expect(out[2].w).toBe(2);
  });
});
