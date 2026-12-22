import { describe, expect, it, vi } from "vitest";

vi.mock("../tauri", () => ({ listen: () => {}, emit: () => {}, invoke: async () => undefined }));
vi.stubGlobal("document", { addEventListener() {}, removeEventListener() {} });

const { carCheckReport, changesSince, findings, mileageDiffers, readingRows, unread, verdict } = await import("./carCheck");
type CarCheckResult = import("./carCheck").CarCheckResult;

const METRIC = { speed: "KilometersPerHour", distance: "Kilometers", temperature: "Celsius", torque: "NewtonMeters", pressure: "KiloPascal", flowRate: "LitresPerHour" };
const US = { ...METRIC, distance: "Miles", temperature: "Fahrenheit", pressure: "PSI" };

const check = (parts: Partial<CarCheckResult> = {}): CarCheckResult => ({
  at: 0, car: null, vin: null, demo: false, stopped: false, codes: [], light: false, readiness: [], tests: [], values: [], odometers: [], faults: [], changes: [], comparedWith: null, ...parts,
});
const value = (id: string, value: number, unit: string) => ({ id, name: id, value, unit });
const misfire = (cylinder: number, count: number) => ({
  ecu: "7E8", monitorId: 0xa1 + cylinder, testId: 0x0c, monitor: "Misfire", test: "", value: count, min: null, max: null, unit: "", decimals: 0, outcome: "passed" as const, cylinder,
});
const texts = (parts: Partial<CarCheckResult>) => findings(check(parts), METRIC).map((one) => `${one.level}: ${one.text}`);

describe("what needs a look", () => {
  it("is nothing on a car with nothing wrong", () => {
    expect(texts({ values: [value("obd.01.0C", 0, "RPM"), value("obd.01.42", 12.5, "V"), value("obd.01.05", 95, "°C"), value("obd.01.31", 5000, "km")] })).toEqual([]);
    expect(verdict(check(), [])).toBe("Nothing stood out");
  });

  it("never takes a part that wasn't read for all clear", () => {
    const some = check({ codes: null, tests: null });
    expect(unread(some)).toEqual(["trouble codes", "test results"]);
    expect(verdict(some, [])).toBe("Couldn't read the trouble codes");
    expect(verdict(check({ values: null }), [])).toBe("Nothing stood out in what was read");
  });

  it("puts problems before things to know, and a permanent copy of a stored code nowhere", () => {
    const code = (name: string, status: string) => ({ name, status, title: "" });
    expect(texts({ light: true, codes: [code("P0301", "PENDING"), code("P0171", "STORED"), code("P0171", "PERMANENT")] })).toEqual([
      "problem: The check engine light is on",
      "problem: 1 stored trouble code",
      "note: 1 pending trouble code",
    ]);
  });

  it("leaves a few misfires alone", () => {
    expect(texts({ tests: [misfire(0, 40), misfire(1, 3), misfire(3, 37)] })).toEqual(["problem: Cylinder 3 misfired 37 times"]);
  });

  it("judges the battery by whether the engine runs", () => {
    const at = (rpm: number, volts: number) => texts({ values: [value("obd.01.0C", rpm, "RPM"), value("obd.01.42", volts, "V")] }).length;
    expect([at(0, 12.4), at(0, 11.7), at(800, 14.1), at(800, 11.9), at(800, 16)]).toEqual([0, 1, 0, 1, 1]);
  });

  it("finds the low tire of a pair, and no fault with a truck's higher rear ones", () => {
    const tires = (...kpa: number[]) => ["fl", "fr", "rl", "rr"].map((at, i) => value(`car.tire_pressure_${at}`, kpa[i], "kPa"));
    expect(texts({ values: tires(235, 232, 171, 228) })).toEqual(["problem: Rear left tire is low: 171 kPa"]);
    expect(texts({ values: tires(240, 240, 480, 478) })).toEqual([]);
    expect(texts({ values: tires(240, 240, 480, 380) })).toEqual(["problem: Rear right tire is low: 380 kPa"]);
  });

  it("only doubts the mileage over computers it reads for certain", () => {
    const at = (km: number, sure: boolean, computer: string | null = "7E0") => ({ computer, km, sure });
    expect(mileageDiffers(check({ odometers: [at(143_180, true), at(143_201, true)] }))).toBe(false);
    expect(mileageDiffers(check({ odometers: [at(143_180, true), at(9_000, false)] }))).toBe(false);
    expect(mileageDiffers(check({ odometers: [at(143_180, true), at(98_000, true)] }))).toBe(true);
  });
});

it("shows the units chosen, whatever they were saved in", () => {
  const read = check({ values: [value("obd.01.05", 90, "°C"), value("car.tire_pressure_fl", 235, "kPa"), value("obd.01.0C", 700, "RPM"), value("car.days_to_service", 1, "days")] });
  expect(readingRows(read, US).map((row) => row.value)).toEqual(["194 °F", "1 day", "34.1 psi"]);
});

describe("since the last check", () => {
  const code = (name: string, status = "STORED") => ({ name, status, title: "" });
  it("says what is new, what is gone and how far it drove", () => {
    const before = check({ light: false, codes: [code("P0301", "PENDING"), code("P0420")], odometers: [{ computer: null, km: 1000, sure: true }], faults: [{ computer: "Brakes", faults: ["01314 · x · present"] }] });
    const now = check({ light: true, codes: [code("P0301"), code("P0171")], odometers: [{ computer: null, km: 1250, sure: true }], faults: [{ computer: "Brakes", faults: ["01314 · x · intermittent"] }, { computer: "Radio", faults: ["9"] }] });
    expect(changesSince(before, now, METRIC).map((one) => one.text)).toEqual([
      "The check engine light came on",
      "New code: P0171",
      "Code gone: P0420",
      "P0301 is now confirmed",
      "Driven 250 km",
    ]);
  });
  it("says nothing about a part one of them didn't read", () => {
    expect(changesSince(check({ codes: null, light: null, tests: null }), check({ codes: [code("P0171")], light: true }), METRIC)).toEqual([]);
    expect(changesSince(check(), check(), METRIC)).toEqual([]);
  });
});

it("writes a report without the VIN", () => {
  const report = carCheckReport(check({ vin: "3VWDP7AJ0DM000000", car: "2013 Volkswagen Golf", codes: [{ name: "P0171", status: "STORED", title: "System Too Lean" }], tests: null, stopped: true }), METRIC);
  expect(report).toContain("2013 Volkswagen Golf");
  expect(report).toContain("P0171  stored     System Too Lean");
  expect(report).toContain("Not read: test results");
  expect(report).toContain("ended early");
  expect(report).not.toContain("3VWDP7AJ0DM000000");
});
