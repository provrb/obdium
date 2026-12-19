import { describe, expect, it } from "vitest";
import { inChosenUnits, limitsText, misfires, resultText, sortTests, testTitle, type MonitorTest } from "./testResults";

const test = (over: Partial<MonitorTest>): MonitorTest => ({
  ecu: "7E8", monitorId: 0x21, testId: 0x80, monitor: "Catalyst, bank 1", test: "", value: 0.5, min: null, max: 0.7,
  unit: "", decimals: 2, outcome: "passed", cylinder: null, ...over,
});

describe("test results", () => {
  it("words limits by which of them exist", () => {
    expect(limitsText(test({}))).toBe("Up to 0.70");
    expect(limitsText(test({ min: 0.1, unit: "V" }))).toBe("0.10 to 0.70 V");
    expect(limitsText(test({ min: 2, max: null, unit: "%", decimals: 0 }))).toBe("At least 2%");
    expect(limitsText(test({ max: null }))).toBe("No limit");
  });
  it("never shows a test that has not run as a zero", () => {
    expect(resultText(test({ value: 0, outcome: "not-run" }))).toBe("None");
  });
  it("names the maker's own tests by number", () => {
    expect(testTitle(test({}))).toBe("Catalyst, bank 1: maker's test 80");
  });
  it("follows the units in Preferences", () => {
    const metric = { speed: "KilometersPerHour", distance: "Kilometers", temperature: "Celsius", torque: "NewtonMeters", pressure: "KiloPascal", flowRate: "LitresPerHour" };
    const imperial = { ...metric, speed: "MilesPerHour", distance: "Miles", temperature: "Fahrenheit", pressure: "PSI" };
    const shown = (over: Partial<MonitorTest>) => {
      const t = inChosenUnits(test(over), imperial);
      return [resultText(t), limitsText(t), t.outcome];
    };
    expect(shown({ value: 90, min: -40, max: 100, unit: "°C", decimals: 1 })).toEqual(["194.0 °F", "-40.0 to 212.0 °F", "passed"]);
    expect(shown({ value: -1.2, min: -0.75, max: null, unit: "kPa", outcome: "failed" })).toEqual(["-0.174 psi", "At least -0.109 psi", "failed"]);
    expect(shown({ value: 500, max: 600, unit: "Pa", decimals: 1 })).toEqual(["0.07252 psi", "Up to 0.08702 psi", "passed"]);
    expect(shown({ value: 0, max: null, unit: "kPa", outcome: "not-run" })[0]).toBe("None");
    expect(shown({ unit: "V" })).toEqual(["0.50 V", "Up to 0.70 V", "passed"]);
    const asSent = test({ unit: "Pa" });
    expect(inChosenUnits(asSent, metric)).toBe(asSent);
    expect(resultText(inChosenUnits(test({ value: 1.25, unit: "kPa" }), { ...metric, pressure: "Pascal" }))).toBe("1250 Pa");
  });
  it("puts failures first", () => {
    const list = sortTests([test({ outcome: "not-run" }), test({}), test({ outcome: "failed", monitorId: 0x31 })]);
    expect(list.map((t) => t.outcome)).toEqual(["failed", "passed", "not-run"]);
  });
  it("keeps a missing misfire count apart from none", () => {
    const rows = misfires([
      test({ cylinder: 0, testId: 0x0b, value: 1 }),
      test({ cylinder: 2, testId: 0x0c, value: 37 }),
      test({ cylinder: 1, testId: 0x0c, value: 0 }),
    ]);
    expect(rows).toEqual([
      { label: "1", latest: 0, average: null },
      { label: "2", latest: 37, average: null },
      { label: "All", latest: null, average: 1 },
    ]);
  });
});
