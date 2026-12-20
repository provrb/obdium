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
  // A layout with two versions: the unit picks
  expect(name("mfr.200-201.2102.72-24", "g/s")).toBe("Intake air mass");
  expect(name("mfr.200-201.2102.72-24", "kPa")).toBe("Intake manifold pressure");
  expect(name("mfr.200-201.210F.48-24", "")).toBe("Misfires, cylinder 3");
  expect(name("mfr.200-203.2101.72-24", "mph")).toBe("Wheel speed, rear right");
});

it("says when a name is only the usual layout", () => {
  expect(blockReading("mfr.200-201.2101.0-24", "RPM")?.confidence).toBe("confirmed");
  expect(blockReading("mfr.200-201.2104.24-24", "V")?.confidence).toBe("other-model");
  expect(blockReading("mfr.200-201.2128.0-24", "V")?.confidence).toBe("confirmed");
});

it("sorts computers by their number, which can have letters", () => {
  const ids = ["mfr.200-25F.2101.0-24", "mfr.200-219.2101.0-24", "mfr.200-201.2101.0-24"];
  expect(blockReadings(ids, () => "").map((one) => one.technical)).toEqual(["01 21 01", "19 21 01", "5F 21 01"]);
});

it("heads each block with what its group is about", () => {
  expect(blockReading("mfr.200-201.2101.0-24", "RPM")?.system).toBe("Block 1 · General engine data");
  expect(blockReading("mfr.200-201.2114.0-24", "")?.system).toBe("Block 20 · Knock control");
  expect(blockReading("mfr.200-201.21FA.0-24", "")?.system).toBe("Block 250");
  expect(blockReading("mfr.200-202.217D.0-24", "")?.system).toBe("Block 125");
  expect(blockReading("mfr.200-219.2101.0-24", "")).toMatchObject({ system: "Block 1", technical: "19 21 01" });
  expect(blockReading("mfr.200-2AA.2101.0-24", "")).toBeNull();
});

it("sorts them by block, once each", () => {
  const ids = ["mfr.200-202.2101.0-24", "mfr.200-201.2110.0-24", "mfr.200-201.2102.24-24", "mfr.200-201.2102.0-24", "mfr.200-201.2102.0-24", "a"];
  expect(blockReadings(ids, () => "").map((one) => `${one.system}: ${one.name}`)).toEqual([
    "Block 2 · General engine data: Value 1",
    "Block 2 · General engine data: Value 2",
    "Block 16 · Ignition and misfires: Misfires, cylinder 4",
    "Block 1: Value 1",
  ]);
});

it("names what a computer says about itself, and its faults", () => {
  expect(blockReading("mfr.200-201.1A9B.0-0", "")).toMatchObject({ name: "Part number", system: "Identification", technical: "01 1A 9B" });
  expect(blockReading("mfr.200-202.1802FF00.0-0", "")).toMatchObject({ name: "Stored faults", system: "Faults", technical: "02 18 02 FF 00" });
  expect(blockReading("mfr.200-201.1A9B.40-0", "")).toBeNull();
  const ids = ["mfr.200-201.2101.0-24", "mfr.200-201.1802FF00.0-0", "mfr.200-201.1A9B.0-0"];
  expect(blockReadings(ids, () => "").map((one) => one.name)).toEqual(["Part number", "Stored faults", "Value 1"]);
});
