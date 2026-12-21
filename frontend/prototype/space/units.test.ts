import { describe, expect, it } from "vitest";
import { formatValue, sourceInfo } from "./sources";
import { shownRange, toShown, toStandard, written } from "./units";

const speed = { unit: "km/h", range: [0, 240] as [number, number] };
const coolant = { unit: "°C", range: [-40, 130] as [number, number] };

describe("scale ranges", () => {
  it("follow the unit shown", () => {
    expect(shownRange(speed, "km/h")).toEqual([0, 240]);
    expect(shownRange(speed, "mph")).toEqual([0, 150]);
    expect(shownRange(coolant, "°F")).toEqual([-40, 270]);
  });

  it("use what the person set, in any unit", () => {
    const own = { min: toStandard(0, "km/h", "mph"), max: toStandard(85, "km/h", "mph") };
    expect(shownRange(speed, "mph", own)).toEqual([0, 85]);
    expect(shownRange(speed, "km/h", own)).toEqual([0, 137]);
  });

  it("ignore a range that makes no sense", () => {
    expect(shownRange(speed, "km/h", { min: 100, max: 100 })).toEqual([0, 240]);
    expect(shownRange(speed, "km/h", { min: 100 })).toEqual([0, 240]);
  });

  it("follow units the way the backend sends them", () => {
    expect(written("MPH")).toBe("mph");
    expect(written("KPA")).toBe("kPa");
    expect(written("Grad")).toBe("Grad");
    expect(shownRange(speed, written("MPH"))).toEqual([0, 150]);
    expect(shownRange({ unit: "kPa", range: [0, 765] }, written("PSI"))).toEqual([0, 120]);
  });

  it("keep decimals that matter in a bigger unit", () => {
    const pressure = sourceInfo("obd.01.0B")!;
    expect(formatValue(pressure, 101, "kPa")).toBe("101");
    expect(formatValue(pressure, 14.6, "psi")).toBe((14.6).toLocaleString());
    expect(formatValue(pressure, 14.6, "psi", 0)).toBe("15");
  });

  it("use the exact mile, as the backend does", () => {
    expect(toShown(160.9344, "km/h", "mph")).toBeCloseTo(100, 6);
    expect(toShown(100000, "km", "mi")).toBeCloseTo(62137.119, 3);
    expect(toStandard(100, "km", "mi")).toBeCloseTo(160.9344, 6);
    expect(toShown(1.609344, "km", "ft")).toBeCloseTo(5280, 6);
  });

  it("leave units they don't know alone", () => {
    expect(toShown(5, "V", "V")).toBe(5);
    expect(toStandard(212, "°C", "°F")).toBeCloseTo(100);
  });
});
