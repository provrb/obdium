import { describe, expect, it } from "vitest";
import { isEquation, onlyReads } from "./equation";

describe("equations", () => {
  it("takes them the way they are written down", () => {
    for (const text of ["A", "(256*A+B)/4", "0.079(256A + B)", "2/65536(256A+B)", "-A+10", "A(2^8) + B", ".5A", "a-40"])
      expect(isEquation(text), text).toBe(true);
  });
  it("refuses what has no value", () => {
    for (const text of ["", "(A+1", "A+", "A)", "*A", "()", "1.2.3A", "A+*B"]) expect(isEquation(text), text).toBe(false);
  });
});

it("only reading services", () => {
  expect(["01", "22", "1a"].every(onlyReads)).toBe(true);
  expect(["04", "08", "11", "14", "2E", "31"].some(onlyReads)).toBe(false);
});
