import { describe, expect, it, vi } from "vitest";

vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem() {}, removeItem() {} });
  vi.stubGlobal("requestAnimationFrame", () => 1);
  vi.stubGlobal("document", { addEventListener() {}, removeEventListener() {} });
  vi.stubGlobal("window", globalThis);
});
vi.mock("../tauri", () => ({ listen: () => {}, emit: () => {}, invoke: async () => null, appWindow: () => ({ close() {} }) }));
const { whyNone } = await import("./MakerReadings");

const golf = { make: "Volkswagen", model: "Golf", year: 2013 };
const silent = { answered: 0, refused: 0, silent: 7 };

describe("a check that found nothing", () => {
  it("blames the car only when the adapter was shown to work", () => {
    expect(whyNone(silent, "alone", golf)).toContain("adapter works");
    expect(whyNone(silent, "no", golf)).toContain("couldn't reach");
    expect(whyNone(silent, "everyone", golf)).toContain("another adapter");
    expect(whyNone({ ...silent, refused: 1 }, "alone", golf)).toContain("1 of its computers replied");
    expect(whyNone(null, null, golf)).toBe("Your car answered none of them.");
  });
});
