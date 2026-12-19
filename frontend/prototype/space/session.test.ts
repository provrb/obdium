// Looking back, markers, recordings, alerts and cars, against the real
// stores with a pretend backend.

import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

const backend = vi.hoisted(() => {
  const handlers = new Map<string, ((data: unknown) => void)[]>();
  const saved = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => saved.get(key) ?? null,
    setItem: (key: string, value: string) => saved.set(key, value),
    removeItem: (key: string) => saved.delete(key),
  });
  vi.stubGlobal("requestAnimationFrame", () => 1);
  vi.stubGlobal("document", { addEventListener() {}, removeEventListener() {} });
  vi.stubGlobal("window", globalThis);
  return {
    saved,
    handlers,
    send: (event: string, data: unknown) => handlers.get(event)?.forEach((handler) => handler(data)),
    invoke: vi.fn(async (): Promise<unknown> => null),
  };
});
vi.mock("../../src/tauri", () => ({
  listen: (event: string, handler: (data: unknown) => void) => backend.handlers.set(event, [...(backend.handlers.get(event) ?? []), handler]),
  emit: () => {},
  invoke: backend.invoke,
  appWindow: () => ({ close() {} }),
}));

import { connection, vehicle } from "../../src/state/connection";
import { onScreen } from "../../src/state/demand";
import { dashboard } from "../../src/state/readings";
import { notifications } from "../../src/state/notifications";
import { cars, carTitle, changeCar, forgetCar } from "../shell/cars";
import { alerts, isOver, pastLimit, removeAlert, saveAlert, type Alert } from "./alerts";
import { mark, markers } from "./markers";
import { closePlayer, openRecording, player, readTracks } from "./recordings";
import { HISTORY_MS, historyStart, isRecorded, latest, longestGap, lookAt, now, samplesOf, stateOf, unitOf, valueThen, view } from "./telemetry";

const rpm = "obd.01.0C";
const card = (name: string, value: number, unit: string) => backend.send("update-card", { name, value, unit });
const golf = { vin: "3VW2K7AJ5FM230423", make: "VOLKSWAGEN", model: "Golf", year: 2015 };

function connect(demo = false) {
  connection.set({ connected: false, vehicleQuiet: false, demo: false });
  vehicle.set({ details: null });
  connection.set({ connected: true, demo });
}

const coolant: Alert = { id: "a", source: "obd.01.05", name: "Coolant temperature", unit: "°C", above: true, limit: 110, car: null, on: true };

const recording = { id: "r", name: "", startedAt: "2026-12-18T10:00:00Z", car: null, carId: null, example: false, lengthMs: 10_000, readings: 1, markers: [] };
const speed = { source: rpm, name: "Engine Speed", t: [1000, 2000, 3000], v: [800, null, 900], units: [[0, "RPM"]] as [number, string][], words: {} };

beforeAll(() => void vi.useFakeTimers());
afterAll(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});
beforeEach(() => {
  closePlayer();
  for (const alert of alerts.get().list) removeAlert(alert.id);
  for (const car of cars.get().list) forgetCar(car.id);
  notifications.set({ items: [] });
  connect();
});

describe("looking back", () => {
  it("shows each reading as it was, and goes back to live", () => {
    card("Engine Speed", 800, "RPM");
    const then = now();
    vi.advanceTimersByTime(5000);
    card("Engine Speed", 2000, "RPM");
    expect(latest(rpm)).toBe(2000);
    lookAt(then + 1000);
    expect(latest(rpm)).toBe(800);
    expect(stateOf(rpm).kind).toBe("live");
    lookAt(now() + 60_000);
    expect(view.get().at).toBeNull();
    expect(latest(rpm)).toBe(2000);
  });
  it("says when a reading wasn't being read, and never shows 0 for it", () => {
    card("Coolant Temp.", 90, "°C");
    vi.advanceTimersByTime(20_000);
    card("Engine Speed", 800, "RPM");
    vi.advanceTimersByTime(5000);
    lookAt(historyStart()! + 1000);
    expect(stateOf(rpm).kind).toBe("not-read");
    expect(latest(rpm)).toBeNull();
  });
  it("has no value for a moment long after a reading was last read", () => {
    card("Coolant Temp.", 90, "°C");
    for (let i = 0; i < 40; i++) {
      vi.advanceTimersByTime(1000);
      card("Engine Speed", 800, "RPM");
    }
    const start = historyStart()!;
    lookAt(start + 5000);
    expect(valueThen("obd.01.05")).toBe(90);
    lookAt(start + 35_000);
    expect(valueThen("obd.01.05")).toBeNull();
    expect(valueThen(rpm)).toBe(800);
  });
  it("draws a line through slow readings, but not across a time nobody read them", () => {
    const read = (times: number, every: number) => {
      for (let i = 0; i < times; i++) {
        vi.advanceTimersByTime(every);
        card("Engine Speed", 800, "RPM");
      }
    };
    read(60, 250);
    expect(longestGap(rpm)).toBe(3000);
    read(1, 30_000);
    expect(longestGap(rpm)).toBe(3000);
    read(40, 5000);
    expect(longestGap(rpm)).toBe(12_500);
  });
  it("goes back ten minutes at most", () => {
    card("Engine Speed", 800, "RPM");
    vi.advanceTimersByTime(HISTORY_MS + 60_000);
    lookAt(0);
    expect(performance.now() - now()).toBeLessThanOrEqual(HISTORY_MS + 1);
  });
});

describe("markers", () => {
  it("marks the moment being looked at, in order, and starts over with a connection", () => {
    card("Engine Speed", 800, "RPM");
    vi.advanceTimersByTime(5000);
    mark("late");
    lookAt(now() - 3000);
    mark("early");
    expect(markers.get().list.map((marker) => marker.note)).toEqual(["early", "late"]);
    connect();
    expect(markers.get().list).toEqual([]);
  });
});

describe("recordings", () => {
  it("shows no value on Live data for one that was last read long before", async () => {
    connection.set({ connected: false });
    const t = Array.from({ length: 60 }, (_, i) => i * 1000);
    const pressure = { source: "obd.01.0B", name: "Manifold Absolute Pressure", t, v: t.map(() => 80), units: [[0, "kPa"]] as [number, string][], words: {} };
    backend.invoke.mockResolvedValueOnce({ recording: { ...recording, lengthMs: 60_000 }, series: [speed, pressure] });
    await openRecording("r");
    player.set({ playing: false });
    const shown = (name: string) => {
      vi.advanceTimersByTime(300);
      const found = dashboard.get().cards.find((one) => one.name === name);
      return found && [found.value, found.unit];
    };
    lookAt(4000);
    expect(shown("Engine Speed")).toEqual([900, "RPM"]);
    lookAt(40_000);
    expect(shown("Engine Speed")?.[1]).toBe("NO DATA");
    expect(shown("Manifold Absolute Pressure")).toEqual([80, "kPa"]);
    lookAt(4000);
    expect(shown("Engine Speed")).toEqual([900, "RPM"]);
  });
  it("keeps gaps, and follows a unit that changed partway", () => {
    const { recorded } = readTracks([{ ...speed, name: "Vehicle Speed", source: "obd.01.0D", v: [10, 20, 12], units: [[0, "km/h"], [2, "mph"]] }]);
    expect(recorded[0].mixed).toBe(true);
    expect(recorded[0].samples.map((sample) => sample.u)).toEqual(["km/h", "km/h", "mph"]);
    expect(readTracks([speed]).recorded[0].samples[1]).toEqual({ t: 2000, v: null });
  });
  it("plays in place of the car, which takes over again when it connects", async () => {
    connection.set({ connected: false });
    backend.invoke.mockResolvedValueOnce({ recording, series: [speed] });
    expect(await openRecording("r")).toBe(true);
    expect(isRecorded()).toBe(true);
    expect(connection.get().connected).toBe(false);
    expect(stateOf("obd.01.05")).toEqual({ kind: "unsupported", why: "It isn't in this recording" });
    lookAt(1500);
    expect([latest(rpm), unitOf(rpm)]).toEqual([800, "rpm"]);
    lookAt(2500);
    expect(latest(rpm)).toBeNull();
    // What a car sends doesn't get into a recording.
    card("Engine Speed", 5000, "RPM");
    expect(samplesOf(rpm).some((sample) => sample.v === 5000)).toBe(false);
    connection.set({ connected: true });
    expect(player.get().open).toBeNull();
    expect(isRecorded()).toBe(false);
  });
  it("stops at its end", async () => {
    connection.set({ connected: false });
    backend.invoke.mockResolvedValueOnce({ recording, series: [speed] });
    await openRecording("r");
    vi.advanceTimersByTime(12_000);
    expect(player.get().playing).toBe(false);
    expect(now()).toBe(10_000);
  });
});

describe("alerts", () => {
  const notice = () => notifications.get().items.find((item) => item.key === "alert-a")?.text;

  it("says so once, then when it's over, and marks it", () => {
    saveAlert(coolant);
    expect(onScreen.get().alerts).toEqual(["obd.01.05"]);
    card("Coolant Temp.", 110, "°C");
    expect(notice()).toBeUndefined();
    card("Coolant Temp.", 112, "°C");
    expect(notice()).toBe("Coolant temperature is above 110 °C.");
    expect(markers.get().list).toHaveLength(1);
    card("Coolant Temp.", 115, "°C");
    // Just under isn't over yet.
    card("Coolant Temp.", 109.5, "°C");
    expect(alerts.get().over.get("a")?.worst).toBe(115);
    card("Coolant Temp.", 90, "°C");
    expect(notice()).toBe("Coolant temperature went above 110 °C.");
    expect(markers.get().list).toHaveLength(1);
  });
  it("compares in its own unit, whatever the preference", () => {
    saveAlert(coolant);
    card("Coolant Temp.", 200, "°F");
    expect(alerts.get().over.size).toBe(0);
    card("Coolant Temp.", 235, "°F");
    expect(alerts.get().over.size).toBe(1);
  });
  it("takes no answer as no answer, not as 0", () => {
    saveAlert({ ...coolant, above: false, limit: 50 });
    card("Coolant Temp.", 0, "NO DATA");
    expect(alerts.get().over.size).toBe(0);
  });
  it("needs a little more to come back than to go over", () => {
    expect(isOver(coolant, 109.5, false, [-40, 215])).toBe(false);
    expect(isOver(coolant, 109.5, true, [-40, 215])).toBe(true);
    expect(isOver(coolant, 100, true, [-40, 215])).toBe(false);
  });
  it("stays quiet for another car, when off, and in a recording", async () => {
    saveAlert({ ...coolant, car: "someone else's" });
    card("Coolant Temp.", 120, "°C");
    saveAlert({ ...coolant, on: false });
    card("Coolant Temp.", 120, "°C");
    expect(alerts.get().over.size).toBe(0);
    saveAlert(coolant);
    connection.set({ connected: false });
    backend.invoke.mockResolvedValueOnce({ recording, series: [{ ...speed, source: "obd.01.05", name: "Coolant Temp.", v: [120, 120, 120], units: [[0, "°C"]] }] });
    await openRecording("r");
    vi.advanceTimersByTime(5000);
    expect(notice()).toBeUndefined();
    // Still coloured.
    expect(pastLimit({ id: "obd.01.05", unit: "°C", range: [-40, 215] } as never, 120, "°C", null)).toBe(true);
  });
});

describe("cars", () => {
  it("knows a car again by its VIN", () => {
    vehicle.set({ details: golf as never });
    const [car] = cars.get().list;
    expect(cars.get().current).toBe(car.id);
    expect(carTitle(car)).toBe("2015 Volkswagen Golf");
    changeCar(car.id, { name: "Daily" });
    connect();
    expect(cars.get().current).toBeNull();
    vehicle.set({ details: golf as never });
    expect(cars.get().list).toHaveLength(1);
    expect(carTitle(cars.get().list[0])).toBe("Daily");
  });
  it("doesn't keep the demo's", () => {
    connect(true);
    vehicle.set({ details: golf as never });
    expect(cars.get().list).toEqual([]);
  });
});
