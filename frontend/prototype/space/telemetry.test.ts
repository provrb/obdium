import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { connection } from "../../src/state/connection";
import { latest, samplesOf, stateOf, resolve } from "./telemetry";
import { setMakerSources, sourceForLegacy } from "./sources";

const handlers = vi.hoisted(() => new Map<string, (data: unknown) => void>());
vi.mock("../../src/tauri", () => ({
  listen: (event: string, handler: (data: unknown) => void) => handlers.set(event, handler),
}));
vi.mock("../../src/state/connection", async () => {
  const { createStore } = await import("../../src/lib/store");
  return { connection: createStore({ connected: false, vehicleQuiet: false, demo: false }) };
});

const rpm = "obd.01.0C";
function card(name: string, value: number, unit: string) {
  handlers.get("update-card")!({ name, value, unit });
}

describe("readings every car shares", () => {
  const supports = (...pids: string[]) =>
    handlers.get("update-pids")!(["0C", "5C"].map((pid) => ({ mode: "01", pid, supported: pids.includes(pid) })));
  beforeEach(() => {
    vi.stubGlobal("requestAnimationFrame", () => 1);
    connection.set({ connected: false, vehicleQuiet: false, demo: false });
    connection.set({ connected: true });
  });

  it("says why a car has none", () => {
    setMakerSources([], new Set(), null);
    expect(stateOf("car.gear")).toMatchObject({ kind: "unsupported", why: expect.stringContaining("which car") });
    setMakerSources([], new Set(), new Map([["car.gear", true], ["car.oil_pressure", false]]));
    expect(stateOf("car.gear").kind).toBe("waiting");
    expect(stateOf("car.oil_pressure")).toMatchObject({ why: expect.stringContaining("didn't answer") });
    expect(stateOf("car.brake_pedal")).toMatchObject({ why: expect.stringContaining("no way") });
  });

  it("takes a standard reading from the maker when the car lacks it", () => {
    setMakerSources([], new Set(), new Map());
    supports("0C");
    expect(stateOf("obd.01.5C").kind).toBe("unsupported");
    setMakerSources([], new Set(), new Map([["obd.01.5C", true]]));
    expect(stateOf("obd.01.5C").kind).toBe("waiting");
    card("Engine oil temperature", 94, "°C");
    expect(latest("obd.01.5C")).toBe(94);
  });
});

describe("shared telemetry", () => {
  beforeAll(() => {
    vi.useFakeTimers();
    vi.stubGlobal("requestAnimationFrame", () => 1);
  });
  afterAll(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });
  beforeEach(() => {
    connection.set({ connected: false, vehicleQuiet: false, demo: false });
    connection.set({ connected: true });
  });
  it("keeps zero distinct from a failed reading and expires old readings", () => {
    card("Engine Speed", 0, "RPM");
    expect(latest(rpm)).toBe(0);
    vi.advanceTimersByTime(4000);
    expect(stateOf(rpm).kind).toBe("stale");
    card("Engine Speed", 0, "NO DATA");
    expect(latest(rpm)).toBeNull();
    card("Engine Speed", NaN, "RPM");
    expect(stateOf(rpm).kind).toBe("no-data");
  });
  it("keeps only adapter readings when the vehicle goes quiet and resets on reconnect", () => {
    card("Engine Speed", 900, "RPM");
    connection.set({ vehicleQuiet: true });
    card("Adapter supply voltage", 12.3, "V");
    card("Control Module Voltage", 14, "V");
    expect(latest("adapter.voltage")).toBe(12.3);
    expect(latest("obd.01.42")).toBeNull();
    expect(stateOf(rpm).kind).toBe("needs-vehicle");
    connection.set({ connected: false });
    expect(stateOf(rpm).kind).toBe("disconnected");
    connection.set({ connected: true, vehicleQuiet: false, demo: true });
    expect(samplesOf(rpm)).toHaveLength(0);
    expect(stateOf("adapter.voltage").kind).toBe("unsupported");
  });
  it("bounds history and clears incompatible units", () => {
    for (let i = 0; i < 2500; i++) card("Vehicle Speed", i, "KPH");
    expect(samplesOf("obd.01.0D")).toHaveLength(2400);
    card("Vehicle Speed", 15, "MPH");
    expect(samplesOf("obd.01.0D")).toHaveLength(1);
  });
  it("distinguishes rail pressure PIDs and falls back after a support survey", () => {
    expect(sourceForLegacy("Fuel Rail Pressure")?.id).toBe("obd.01.22");
    expect(sourceForLegacy("Fuel Rail Gauge Pressure")?.id).toBe("obd.01.23");
    handlers.get("update-pids")!([{ mode: "01", pid: "22", supported: false }, { mode: "01", pid: "23", supported: true }]);
    expect(resolve(["obd.01.22", "obd.01.23"])).toEqual({ id: "obd.01.23", fallback: true });
  });
});
