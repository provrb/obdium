import { describe, expect, it } from "vitest";
import type { SpaceEntry } from "./library";
import { firstSlot, moved, pinnedInOrder, recentInOrder } from "./reorder";

const space = (id: string, pinned = false) => ({ id, pinned }) as SpaceEntry;
const ids = (spaces: SpaceEntry[]) => spaces.map((s) => s.id).join("");

describe("sidebar order", () => {
  it("keeps pinned Spaces as dragged and puts new pins last", () => {
    const spaces = [space("a", true), space("b"), space("c", true), space("d", true)];
    expect(ids(pinnedInOrder(spaces, ["d", "a"]))).toBe("dac");
    expect(ids(pinnedInOrder(spaces, []))).toBe("acd");
  });

  it("keeps dragged recents in order without pinning down the rest", () => {
    const recent = ["a", "b", "c", "d"].map((id) => space(id));
    expect(ids(recentInOrder(recent, ["d", "b"]))).toBe("adcb");
    expect(ids(recentInOrder(recent, ["x"]))).toBe("abcd");
  });

  it("moves a row past others", () => {
    expect(moved(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    expect(moved(["a", "b", "c"], 2, 0)).toEqual(["c", "a", "b"]);
  });

  it("keeps Spaces under the Recent label when nothing is pinned", () => {
    expect(firstSlot(["#recent", "a"])).toBe(1);
    expect(firstSlot(["a", "#recent", "b"])).toBe(0);
  });
});
