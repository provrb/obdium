import { expect, it } from "vitest";
import { computersOf } from "./computers";
import type { CarReadings, MakerReading } from "./maker";

const reading = (id: string, technical: string, system: string): MakerReading =>
  ({ id, name: id, system, unit: "", decimals: 0, low: null, high: null, states: null, confidence: "confirmed", technical, request: 0 });
const car = (readings: MakerReading[]) => ({ readings }) as CarReadings;

it("groups readings by the computer that answers them, and merges the two ways to the engine", () => {
  const list = computersOf(
    car([
      reading("a", "7E0 22 1940", "Engine"),
      reading("b", "01 21 03", "Block 3 · General engine data"),
      reading("c", "746 22 2605", "Climate"),
      reading("d", "7A0 22 0001", "Fuel"),
    ]),
    new Set(["a", "c"]),
  );
  const engine = list.find((c) => c.name === "Engine")!;
  expect(engine.addresses.slice().sort()).toEqual(["01", "7E0"]);
  expect(engine.readings.length).toBe(2);
  expect(engine.answered).toBe(1);
  expect(engine.ways).toEqual([
    { address: "7E0", protocol: "UDS" },
    { address: "01", protocol: "VW TP 2.0" },
  ]);
  // An unknown address is named by its readings' system.
  expect(list.find((c) => c.addresses[0] === "7A0")!.name).toBe("Fuel");
  // The ones answering come first.
  expect(list[0].answered).toBeGreaterThan(0);
});

it("has no computers without a car", () => {
  expect(computersOf(null, null)).toEqual([]);
});

it("names a Honda's computers, and only a Honda's", () => {
  const readings = [
    reading("a", "18DA0EF1 22 2610", "Engine"),
    reading("b", "18DA10F1 22 2610", "Engine"),
    reading("c", "18DA30F1 19 02 2D", "Faults"),
    reading("d", "18DA30F1 22 F1 81", "Identification"),
  ];
  const named = (make: string) => computersOf({ ...car(readings), make }, new Set(["c"])).map((c) => [c.name, c.readings.length]);
  expect(named("Honda")).toEqual([["Steering", 2], ["Engine", 2]]);
  expect(named("Acura")).toEqual(named("Honda"));
  expect(named("Jeep").map(([name]) => name)).not.toContain("Steering");
});
