import { expect, it } from "vitest";
import { blockReading, blockReadings, isBlock } from "./blocks";

it("reads a block's id the way the backend writes it", () => {
  expect(blockReading("mfr.200-201.2103.24-24", "°C")).toMatchObject({ unit: "°C", technical: "01 21 03" });
  expect(isBlock("mfr.7E0-7E8.221940.0-8")).toBe(false);
});

it("names what's published, and only when the value is that kind", () => {
  const name = (id: string, unit: string) => blockReading(id, unit)?.name;
  expect(name("mfr.200-201.2101.0-24", "RPM")).toBe("Engine speed");
  expect(name("mfr.200-201.2101.24-24", "°C")).toBe("Coolant temperature");
  // Converted to the reader's units, still a temperature
  expect(name("mfr.200-201.2101.24-24", "°F")).toBe("Coolant temperature");
  // Not a temperature where one is expected: another engine's layout
  expect(name("mfr.200-201.2101.24-24", "V")).toBe("Voltage, value 2");
  expect(name("mfr.200-202.2105.0-24", "°C")).toBe("Gearbox fluid temperature");
  expect(name("mfr.200-201.2114.48-24", "")).toBe("Value 3");
});

it("heads each block with what its group is about", () => {
  expect(blockReading("mfr.200-201.2101.0-24", "RPM")?.system).toBe("Block 1 · General engine data");
  expect(blockReading("mfr.200-201.2114.0-24", "")?.system).toBe("Block 20 · Knock control");
  expect(blockReading("mfr.200-201.21FA.0-24", "")?.system).toBe("Block 250");
  expect(blockReading("mfr.200-202.217D.0-24", "")?.system).toBe("Gearbox block 125");
});

it("sorts them by block, once each", () => {
  const ids = ["mfr.200-202.2101.0-24", "mfr.200-201.2110.0-24", "mfr.200-201.2102.24-24", "mfr.200-201.2102.0-24", "mfr.200-201.2102.0-24", "a"];
  expect(blockReadings(ids, () => "").map((one) => `${one.system}: ${one.name}`)).toEqual([
    "Block 2 · General engine data: Value 1",
    "Block 2 · General engine data: Value 2",
    "Block 16 · Ignition and misfires: Value 1",
    "Gearbox block 1: Value 1",
  ]);
});
