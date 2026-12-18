import { describe, expect, it } from "vitest";
import { graphSpan } from "./graph";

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
