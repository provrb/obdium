import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../tauri", () => ({ listen: () => {}, emit: () => {}, invoke: async () => undefined }));
vi.stubGlobal("document", { addEventListener() {}, removeEventListener() {} });

const { dayOf, news, scanNames, scanRows } = await import("./scanRows");
type CarCheckResult = import("./carCheck").CarCheckResult;

const METRIC = { speed: "KilometersPerHour", distance: "Kilometers", temperature: "Celsius", torque: "NewtonMeters", pressure: "KiloPascal", flowRate: "LitresPerHour" };
const check = (parts: Partial<CarCheckResult> = {}): CarCheckResult => ({
  at: 0, car: null, vin: null, demo: false, stopped: false, codes: null, light: null, readiness: null, tests: null, values: null, odometers: [], faults: [], changes: [], comparedWith: null, ...parts,
});
const rows = (parts: Partial<CarCheckResult>) => scanRows(check(parts), METRIC);
const said = (parts: Partial<CarCheckResult>) => rows(parts).map(({ name, say, more }) => [name, say, more].filter(Boolean).join(" | "));
const code = (name: string, status = "STORED", title = "Title") => ({ name, status, title });
const value = (id: string, value: number, unit: string) => ({ id, name: id, value, unit });
const test = (parts: object) => ({ ecu: "7E8", monitorId: 1, testId: 1, monitor: "Catalyst", test: "", value: 1, min: null, max: 2, unit: "", decimals: 0, outcome: "passed" as const, cylinder: null, ...parts });
const misfire = (cylinder: number, count: number) => test({ monitorId: 0xa1 + cylinder, testId: 0x0c, monitor: "Misfire", value: count, max: null, cylinder });

describe("the rows of a scan", () => {
  it("has none for what the car didn't answer", () => {
    expect(rows({})).toEqual([]);
    expect(rows({ readiness: [{ name: "EGR", available: false, complete: false }], values: [] })).toEqual([]);
  });

  it("never calls tests passed that a car doesn't share or hasn't run", () => {
    expect(said({ tests: [] })).toEqual(["Misfires & self-tests | This car doesn't share them"]);
    expect(said({ tests: [test({ outcome: "not-run" })] })).toEqual(["Misfires & self-tests | No results yet"]);
    expect(said({ tests: [test({})] })).toEqual(["Misfires & self-tests | All tests passed"]);
    expect(said({ tests: [test({}), misfire(1, 0)] })).toEqual(["Misfires & self-tests | No misfires | All tests passed"]);
    expect(said({ tests: [misfire(1, 4), misfire(2, 0)] })).toEqual(["Misfires & self-tests | 4 misfires"]);
    expect(said({ tests: [misfire(3, 37), misfire(1, 1)] })).toEqual(["Misfires & self-tests | Cylinder 3 misfired | 37 times"]);
    expect(said({ tests: [test({ outcome: "failed" }), misfire(1, 0)] })).toEqual(["Misfires & self-tests | 1 test failed | Catalyst"]);
  });

  it("counts permanent codes, but not the copy of a stored one", () => {
    expect(said({ codes: [] })).toEqual(["Trouble codes | No codes"]);
    expect(said({ codes: [code("P0420", "PERMANENT", "Catalyst Low")] })).toEqual(["Trouble codes | 1 permanent | P0420 Catalyst Low"]);
    expect(said({ codes: [code("P0171"), code("P0171", "PERMANENT"), code("P0301", "PENDING")] })).toEqual(["Trouble codes | 1 stored, 1 pending | P0171 Title"]);
  });

  it("says when codes were cleared and how long the light has been on", () => {
    const [row] = rows({ codes: [], light: true, values: [value("obd.01.31", 2140, "km"), value("obd.01.21", 60, "km")] });
    expect(row.lines).toEqual([["Codes", "None stored or pending"], ["Check engine light", "On"], ["Driven with it on", "60 km"], ["Codes last cleared", "2,140 km ago"]]);
  });

  it("shows each fault as the module gave it", () => {
    const [row] = rows({ faults: [{ computer: "Brakes", faults: ["01314 · No signal · intermittent", "00283 · Sensor · present"] }, { computer: "Airbag", faults: [] }] });
    expect([row.say, row.more]).toEqual(["Faults in 1 of 2", "Brakes"]);
    expect(row.lines).toEqual([["Brakes", "01314 · No signal · intermittent"], ["", "00283 · Sensor · present"], ["No faults", "Airbag"]]);
  });

  it("puts a problem first in the row it belongs to", () => {
    const tires = (...kpa: number[]) => ["fl", "fr", "rl", "rr"].map((at, i) => value(`car.tire_pressure_${at}`, kpa[i], "kPa"));
    expect(said({ values: [value("obd.01.42", 14.1, "V"), value("obd.01.05", 90, "°C"), ...tires(235, 232, 230, 228)] })).toEqual(["Battery & temperatures | 14.1 V, 90 °C", "Tires | 235, 232, 230, 228 kPa"]);
    expect(said({ values: [value("obd.01.42", 11.8, "V"), ...tires(235, 232, 171, 228)] })).toEqual(["Battery & temperatures | The battery is low: 11.8 V", "Tires | Rear left tire is low: 171 kPa"]);
    expect(said({ values: [value("car.oil_life", 62, "%")] })).toEqual(["Service | 62% | Oil life left"]);
  });

  it("lists what changed, and how far it drove by the mileage", () => {
    const changes = [{ kind: "worse" as const, text: "New code: P0171", code: "P0171" }, { kind: "same" as const, text: "Driven 41 km", driven: 41 }];
    const all = rows({ codes: [code("P0171")], odometers: [{ computer: null, km: 143_201, sure: true }], changes, comparedWith: Date.now() });
    expect(all.map((row) => row.id)).toEqual(["codes", "mileage", "changes"]);
    expect(all[0].more).toBe("P0171 is new");
    expect(all[1].more).toBe("41 km since the last scan");
    expect(all[2].say).toBe("1 change");
    expect(all[2].lines.map(([, text]) => text)).toEqual(["New code: P0171", "Driven 41 km"]);
  });
});

describe("when a scan was", () => {
  const at = (...parts: [number, number, number, number]) => new Date(...parts).getTime();
  beforeEach(() => void vi.useFakeTimers({ now: at(2026, 11, 22, 9) }));
  afterEach(() => void vi.useRealTimers());

  it("names scans by day, and by time where a day has two", () => {
    const names = scanNames([at(2026, 11, 22, 8), at(2026, 11, 21, 1), at(2026, 11, 3, 8), at(2026, 11, 3, 7), at(2026, 10, 12, 8), at(2025, 11, 3, 8)].map((one) => ({ at: one })));
    expect(names[0]).toMatch(/^Today, 8:00/);
    expect(names[1]).toMatch(/^Yesterday, 1:00/);
    expect(names[2]).toMatch(/^December 3, 8:00/);
    expect(names[3]).toMatch(/^December 3, 7:00/);
    expect(names.slice(4)).toEqual(["November 12", "December 3, 2025"]);
    expect([dayOf(at(2026, 11, 22, 0)), dayOf(at(2026, 11, 21, 0)), dayOf(at(2026, 11, 20, 23))]).toEqual(["today", "yesterday", "December 20"]);
  });

  it("says what is new in a few words", () => {
    const yesterday = at(2026, 11, 21, 12);
    const fresh = (...names: string[]) => names.map((name) => ({ kind: "worse" as const, text: name, code: name }));
    expect(news(check())).toBe("First scan");
    expect(news(check({ comparedWith: yesterday }))).toBe("Nothing new since yesterday");
    expect(news(check({ comparedWith: yesterday, changes: fresh("P0171", "P0303") }))).toBe("P0171 and P0303 are new since yesterday");
    expect(news(check({ comparedWith: yesterday, changes: fresh("A", "B", "C") }))).toBe("3 codes are new since yesterday");
    expect(news(check({ comparedWith: yesterday, changes: [{ kind: "better", text: "x", code: "P0171" }] }))).toBe("P0171 is gone since yesterday");
    expect(news(check({ comparedWith: yesterday, stopped: true }))).toBe("Scan stopped early");
  });
});
