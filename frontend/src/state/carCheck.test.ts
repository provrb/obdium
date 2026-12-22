import { beforeEach, describe, expect, it, vi } from "vitest";

const { heard, sent, saved } = vi.hoisted(() => {
  const saved = new Map<string, string>();
  vi.stubGlobal("localStorage", { getItem: (key: string) => saved.get(key) ?? null, setItem: (key: string, value: string) => void saved.set(key, value), removeItem() {} });
  vi.stubGlobal("requestAnimationFrame", () => 1);
  vi.stubGlobal("document", { addEventListener() {}, removeEventListener() {} });
  vi.stubGlobal("window", globalThis);
  return { heard: new Map<string, (payload: unknown) => void>(), sent: [] as [string, unknown][], saved };
});
vi.mock("../tauri", () => ({
  listen: (name: string, run: (payload: unknown) => void) => {
    const before = heard.get(name);
    heard.set(name, before ? (payload) => (before(payload), run(payload)) : run);
  },
  emit: (name: string, payload: unknown) => void sent.push([name, payload]),
  invoke: async () => null,
  writeText: async () => {},
  sleep: () => new Promise(() => {}),
  appWindow: () => ({ close() {} }),
}));
const { carCheck, forgetCarCheck, startCarCheck, stopCarCheck } = await import("./carCheck");
const { clearDtcs, dtcs } = await import("./dtcs");

const hear = (name: string, payload: unknown) => heard.get(name)!(payload);
const settle = async () => { for (let i = 0; i < 20; i++) await Promise.resolve(); };
const lastSent = () => sent.at(-1)!;
const GOLF = { vin: "GOLF", make: "VOLKSWAGEN", model: "Golf", year: 2013 };
const READ = { checkEngineLight: false, values: [], odometers: [{ computer: null, km: 1000, sure: true }], faults: [], stopped: false };
const status = (payload: object) => hear("connection-status", { connected: true, serialPort: "COM3", baudRate: 38400, protocol: 0, message: "", vehicleResponding: true, ...payload });

async function upTo(step: number, codes: string[] = []) {
  if (step > 0) { hear("update-dtcs", codes.map((name) => ({ name, status: "STORED" }))); await settle(); }
  if (step > 1) { hear("update-readiness-tests", [{ name: "Misfire", available: true, complete: true }]); await settle(); }
  if (step > 2) { hear("update-monitor-tests", []); await settle(); }
}
function finish(read: object | null) {
  const { run } = sent.filter(([name]) => name === "car-check").at(-1)![1] as { run: number };
  hear("car-check-result", { run, check: read });
  return settle();
}

beforeEach(async () => {
  status({ connected: false });
  await settle();
  for (const vin of Object.keys(carCheck.get().history)) forgetCarCheck(vin);
  saved.clear();
  sent.length = 0;
  status({});
  hear("vehicle-details", GOLF);
  await settle();
});

describe("checking a car", () => {
  it("asks what each page asks, one after the other, and keeps the result", async () => {
    const over = startCarCheck();
    expect(lastSent()[0]).toBe("get-dtcs");
    await upTo(1, ["P0171"]);
    expect(lastSent()[0]).toBe("get-readiness-tests");
    await upTo(2, ["P0171"]);
    expect(lastSent()[0]).toBe("get-monitor-tests");
    hear("update-monitor-tests", []);
    await settle();
    expect(lastSent()).toEqual(["car-check", { run: expect.any(Number), maker: true }]);
    await finish(READ);
    await over;
    expect(carCheck.get()).toMatchObject({ running: null, problem: null, result: { car: "2013 Volkswagen Golf", stopped: false, codes: [{ name: "P0171" }], tests: [], comparedWith: null } });

    status({ connected: false });
    expect(carCheck.get().result?.codes).toHaveLength(1);
    expect(dtcs.get().codes).toHaveLength(1);

    // Another car may be next; the same one gets its own back.
    status({});
    expect(carCheck.get().result).toBeNull();
    hear("vehicle-details", { ...GOLF, vin: "OTHER" });
    expect(carCheck.get().result).toBeNull();
    hear("vehicle-details", GOLF);
    expect(carCheck.get().result?.vin).toBe("GOLF");
    forgetCarCheck("GOLF");
    expect(carCheck.get().result).toBeNull();
  });

  it("says what changed since the last one", async () => {
    let over = startCarCheck();
    await upTo(3, ["P0171"]);
    await finish(READ);
    await over;
    over = startCarCheck();
    await upTo(3);
    await finish({ ...READ, odometers: [{ computer: null, km: 1100, sure: true }] });
    await over;
    expect(carCheck.get().result?.changes.map((one) => one.text)).toEqual(["Code gone: P0171", "Driven 100 km"]);
  });

  it("keeps what it has when the car goes away, and doesn't save it", async () => {
    const over = startCarCheck();
    await upTo(1, ["P0171"]);
    status({ connected: false });
    await over;
    expect(carCheck.get().result).toMatchObject({ stopped: true, codes: [{ name: "P0171" }], readiness: null, tests: null, values: null, vin: "GOLF" });
    expect(saved.has("obdium.carChecks")).toBe(false);
  });

  it("stops when asked, with the readings so far", async () => {
    const over = startCarCheck();
    await upTo(3);
    stopCarCheck();
    expect(lastSent()[0]).toBe("stop-car-check");
    await settle();
    expect(carCheck.get().running).not.toBeNull();
    await finish({ ...READ, stopped: true });
    await over;
    expect(carCheck.get().result).toMatchObject({ stopped: true, odometers: [{ km: 1000 }] });
  });

  it("doesn't call a car that never answered fine", async () => {
    const over = startCarCheck();
    hear("update-dtcs", null);
    await settle();
    hear("update-readiness-tests", null);
    await settle();
    hear("update-monitor-tests", null);
    await settle();
    await finish(null);
    await over;
    expect(carCheck.get()).toMatchObject({ result: null, problem: expect.stringContaining("didn't answer") });
  });

  it("keeps the earlier scans of each car, and forgets them with it", async () => {
    vi.spyOn(Date, "now").mockImplementation(() => now);
    let now = 1000;
    const scanOnce = async () => {
      now++;
      const over = startCarCheck();
      await upTo(3);
      await finish(READ);
      await over;
    };
    for (const _ of Array(17)) await scanOnce();
    const kept = () => carCheck.get().history;
    expect(kept().GOLF.map((one) => one.at)).toEqual(Array.from({ length: 15 }, (_, i) => 1017 - i));
    expect(JSON.parse(saved.get("obdium.carChecks")!).GOLF).toHaveLength(15);

    status({ connected: false });
    status({});
    hear("vehicle-details", { ...GOLF, vin: "BUICK" });
    await scanOnce();
    expect([kept().GOLF.length, kept().BUICK.length, carCheck.get().result?.comparedWith]).toEqual([15, 1, null]);
    forgetCarCheck("GOLF");
    expect(Object.keys(kept())).toEqual(["BUICK"]);
    expect(carCheck.get().result?.vin).toBe("BUICK");
    forgetCarCheck("BUICK");
    vi.restoreAllMocks();
  });

  it("knows when a result no longer says how the car is", async () => {
    const over = startCarCheck();
    await upTo(3, ["P0171"]);
    await finish(READ);
    await over;
    expect(carCheck.get().current).toBe(true);
    clearDtcs();
    hear("clear-dtcs-result", "refused");
    expect(carCheck.get().current).toBe(true);
    clearDtcs();
    hear("clear-dtcs-result", null);
    expect(carCheck.get().current).toBe(false);

    status({ connected: false });
    status({});
    hear("vehicle-details", GOLF);
    expect(carCheck.get()).toMatchObject({ current: false, result: { vin: "GOLF" } });
  });

  it("drops the demo's result when leaving it", async () => {
    status({ connected: false });
    status({ serialPort: "DEMO MODE" });
    const over = startCarCheck();
    await upTo(3);
    await finish(READ);
    await over;
    expect(carCheck.get().result).toMatchObject({ demo: true, vin: null });
    status({ connected: false });
    expect(carCheck.get().result).toBeNull();
    expect(saved.has("obdium.carChecks")).toBe(false);
  });

  it("lists a fault once when the scan has it too", async () => {
    const over = startCarCheck();
    await upTo(3, ["P0171"]);
    await finish({ ...READ, faults: [{ computer: "7E0", faults: ["P0171 00 · System Too Lean · present"] }, { computer: "241", faults: ["U1111 00 · x"] }] });
    await over;
    expect(carCheck.get().result?.faults).toEqual([{ computer: "Module 241", faults: ["U1111 00 · x"] }]);
  });
});
