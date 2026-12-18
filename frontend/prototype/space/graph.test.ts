import { describe, expect, it } from "vitest";
import { graphSpan, perSecond } from "./graph";

describe("graph time axis", () => {
  it("fills longer windows with available history and caps shorter ones", () => {
    const series = [[{ t: 10000, v: 0 }, { t: 100000, v: 3 }]];
    expect(graphSpan(100000, 60000, series)).toBe(60000);
    expect(graphSpan(100000, 300000, series)).toBe(90000);
    expect(graphSpan(100000, 600000, series)).toBe(90000);
  });

  it("preserves gaps and aligns sources that start at different times", () => {
    const series = [
      [{ t: 1000, v: null }, { t: 5000, v: 0 }, { t: 6000, v: null }],
      [{ t: 9000, v: 1 }],
    ];
    expect(graphSpan(15000, 60000, series)).toBe(10000);
  });

  it("keeps a finite scale while waiting for samples", () => {
    expect(graphSpan(100, 60000, [[]])).toBe(1000);
    expect(graphSpan(100, 60000, [[{ t: 100, v: 0 }]])).toBe(1000);
  });
});

describe("perSecond", () => {
  const read = (samples: [number, number | null][], end: number, window = 60) => perSecond(samples.map(([t, v]) => ({ t, v })), end, window).map((point) => point.v);

  it("has a value for each second, from the first on", () => {
    expect(read([[1100, 5], [2100, 6], [2600, 7]], 3)).toEqual([5, 7, 7]);
  });
  it("leaves a gap where nothing was read", () => {
    expect(read([[0, 5], [1000, null], [8000, 6]], 8)).toEqual([5, null, null, null, null, null, null, null, 6]);
    expect(read([[0, 5]], 5)).toEqual([5, 5, 5, 5, null, null]);
  });
  it("shows only the window", () => {
    expect(read([[0, 1], [1000, 2], [2000, 3]], 2, 1)).toEqual([2, 3]);
  });
});
