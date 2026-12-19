import { describe, expect, it } from "vitest";
import { wheels } from "./RollingNumber";

const window = (value: number) => wheels(value).map(({ digit, turn }) => [digit, Number(turn.toFixed(2))]);

describe("a rolling number", () => {
  it("stands still on a whole number", () => {
    for (const value of [0, 7, 10, 60, 109, 1000]) {
      expect(wheels(value).map((wheel) => wheel.digit).join("")).toBe(String(value));
      expect(wheels(value).every((wheel) => wheel.turn === 0)).toBe(true);
    }
  });

  it("turns the next wheel only as the last one passes 9", () => {
    expect(window(18.5)).toEqual([["1", 0], ["8", 0.5]]);
    expect(window(19.5)).toEqual([["1", 0.5], ["9", 0.5]]);
    expect(window(199.25)).toEqual([["1", 0.25], ["9", 0.25], ["9", 0.25]]);
  });

  it("brings in a new wheel from blank", () => {
    expect(window(9.5)).toEqual([["", 0.5], ["9", 0.5]]);
    expect(wheels(9.5).map((wheel) => wheel.next)).toEqual(["1", "0"]);
  });
});
