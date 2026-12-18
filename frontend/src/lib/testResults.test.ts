import { describe, expect, it } from "vitest";
import { limitsText, misfires, resultText, sortTests, testTitle, type MonitorTest } from "./testResults";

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
