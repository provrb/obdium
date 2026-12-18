import { describe, expect, it } from "vitest";
import type { SourceInfo } from "./sources";
import { tirePressures, tireSources, wheelOf } from "./tires";

const reading = (name: string, unit = "PSI", id = "mfr.750-758.222A01.0-8") => ({ id, name, unit }) as SourceInfo;

describe("tire pressures", () => {
  it("are matched to wheels however the maker words them", () => {
    const wheels = {
      "Front left tire pressure": "fl",
      "Right front tire pressure": "fr",
      "Tire pressure rear left": "rl",
      "Tire pressure, rear right outer": "rr",
      "Front left tire current pressure": "fl",
      "Rear right tire pressure (750 22 2A04) #2": "rr",
    };
    for (const [name, wheel] of Object.entries(wheels)) expect(wheelOf(reading(name)), name).toBe(wheel);
  });

  it("aren't confused with limits, warnings or numbered sensors", () => {
    for (const name of [
      "Front left tire pressure, set point",
      "Front left tire specified pressure",
      "Front left tire warning pressure",
      "Front left tire pressure, warning",
      "Rear left inner tire pressure",
      "Spare tire pressure",
      "Tire pressure 1, set 2",
      "Wheel 1 pressure",
    ])
      expect(wheelOf(reading(name)), name).toBeNull();
    expect(wheelOf(reading("Front left tire temperature", "°C"))).toBeNull();
    expect(wheelOf(reading("Front left tire pressure alert", ""))).toBeNull();
  });

  it("come from the set with all four wheels", () => {
    const four = ["Front left", "Front right", "Rear left", "Rear right"].map((w, i) => reading(`${w} tire pressure`, "bar", `mfr.760-768.22000${i}.0-8`));
    const { wheels } = tireSources([reading("Front left tire pressure"), ...four]);
    expect(Object.values(wheels).map((s) => s.unit)).toEqual(["bar", "bar", "bar", "bar"]);
    expect(tireSources([reading("Wheel 1 pressure")])).toEqual({ wheels: {}, any: true });
  });

  it("are shown in the chosen unit", () => {
    const read = [{ value: 2.3, unit: "bar" }, { value: 33, unit: "PSI" }, { value: 230, unit: "KPA" }, null];
    expect(tirePressures(read, "kPa")).toEqual(["230", "228", "230", null]);
    expect(tirePressures(read, "psi")).toEqual(["33.4", "33.0", "33.4", null]);
  });

  it("never show sleeping sensors as flat tires", () => {
    const zero = { value: 0, unit: "bar" };
    expect(tirePressures([zero, zero, zero, zero], "kPa")).toEqual([null, null, null, null]);
    expect(tirePressures([zero, { value: 2.3, unit: "bar" }, null, { value: 65535, unit: "kPa" }], "kPa")).toEqual(["0", "230", null, null]);
  });
});
