import { expect, it, vi } from "vitest";

vi.mock("../tauri", () => ({ listen: () => {}, emit: () => {}, invoke: async () => undefined, writeText: async () => {} }));
vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {}, removeItem: () => {} });
vi.stubGlobal("requestAnimationFrame", () => 1);
vi.stubGlobal("document", { addEventListener() {}, removeEventListener() {} });
vi.stubGlobal("window", globalThis);
vi.useFakeTimers();

const { codeTitle, dtcs, isMakersCar, makerMeaning, makerNote } = await import("./dtcs");
const { connection } = await import("./connection");

const u1026 = {
  description: "Ford: SCP (J1850) Invalid or Missing Data for Engine RPM",
  offline: { system: "Network", generic: false },
  guide: null,
};

it("reads whose meaning a title is", () => {
  expect(makerMeaning(u1026.description)).toEqual({ maker: "Ford", meaning: "SCP (J1850) Invalid or Missing Data for Engine RPM" });
  expect(makerMeaning("GM: Rear Speed Sensor")?.maker).toBe("GM");
  expect(makerMeaning("Right Front Wheel Speed Sensor Supply (GM: Left Front Wheel Speed Sensor)")).toBeNull();
  expect(makerMeaning("constructor: x")).toBeNull();
  expect(isMakersCar("Ford", "Lincoln")).toBe(true);
  expect(isMakersCar("GM", "Vauxhall / Opel")).toBe(true);
  expect(isMakersCar("Ford", "Nissan")).toBe(false);
});

it("never shows another maker's meaning as the title", () => {
  expect(codeTitle(u1026, "Nissan")).toBe("Meaning depends on the maker");
  expect(makerNote(u1026, false, "Nissan")).toBe(
    "OBDium only has Ford's meaning for this code: SCP (J1850) Invalid or Missing Data for Engine RPM. Nissan may use it for something else.",
  );
  // On a Ford it is the meaning; with no car, the label says whose it is.
  expect(codeTitle(u1026, "Ford")).toBe("SCP (J1850) Invalid or Missing Data for Engine RPM");
  expect(makerNote(u1026, false, "Ford")).toContain("may be wrong for Ford");
  expect(codeTitle(u1026, null)).toBe(u1026.description);
});

it("handles codes with no title", () => {
  const u1000 = { description: "none", offline: { system: "Network", generic: false }, guide: null };
  expect(codeTitle(u1000, "Nissan")).toBe("No description available");
  expect(makerNote(u1000, false, "Nissan")).toBe("Each manufacturer defines this code differently. Look it up for Nissan.");
  expect(codeTitle({ description: null }, null)).toBe("No description available");
});

it("says when a guide is another maker's", () => {
  const c0110 = { description: "GM: ABS Pump Motor Circuit", offline: { system: "Chassis", generic: true }, guide: { summary: "", causes: [], symptoms: [] } };
  expect(makerNote(c0110, false, "Toyota")).toContain("The details below are GM's.");
  expect(makerNote(c0110, false, "Chevrolet")).toBeNull();
  expect(codeTitle(c0110, "Chevrolet")).toBe("ABS Pump Motor Circuit");
});

it("keeps the codes after disconnecting, until another connection starts", () => {
  connection.set({ connected: true });
  const scannedAt = new Date();
  const read = { codes: [{ name: "P0171", status: "STORED" as const }], scanned: true, scannedAt, vehicle: { make: "VOLKSWAGEN", model: "Golf", year: 2013 }, freezeFrame: { code: "P0171" } };
  dtcs.set({ ...read, scanning: true, clearing: true });

  // The car goes quiet and comes back: the same car.
  connection.set({ vehicleQuiet: true });
  connection.set({ vehicleQuiet: false });
  expect(dtcs.get()).toMatchObject({ ...read, scanning: true });

  connection.set({ connected: false });
  expect(dtcs.get()).toMatchObject({ ...read, scanning: false, clearing: false });
  // An attempt that fails doesn't take them away either.
  connection.set({ connected: false, failed: true });
  expect(dtcs.get().codes).toHaveLength(1);

  connection.set({ connected: true });
  expect(dtcs.get()).toMatchObject({ codes: [], scanned: false, scannedAt: null, vehicle: null, freezeFrame: null });
});
