import { beforeEach, describe, expect, it, vi } from "vitest";

const { heard, sent } = vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem() {}, removeItem() {} });
  vi.stubGlobal("requestAnimationFrame", () => 1);
  vi.stubGlobal("document", { addEventListener() {}, removeEventListener() {} });
  vi.stubGlobal("window", globalThis);
  return { heard: new Map<string, (payload: unknown) => void>(), sent: [] as [string, unknown][] };
});
vi.mock("../tauri", () => ({
  // Every handler of an event hears it, as with the real bridge.
  listen: (name: string, run: (payload: unknown) => void) => {
    const before = heard.get(name);
    heard.set(name, before ? (payload) => (before(payload), run(payload)) : run);
  },
  emit: (name: string, payload: unknown) => sent.push([name, payload]),
  invoke: async () => null,
  appWindow: () => ({ close() {} }),
}));
const { checkCar, maker } = await import("./maker");
const { parts, timeLeft } = await import("../components/CheckProgress");

const reading = (id: string) => ({ id, name: id, system: "", unit: "", decimals: 0, low: null, high: null, states: null, confidence: "confirmed", technical: id, request: 0 });
const progress = (payload: object) =>
  heard.get("maker-check")!({ done: 0, total: 4, first: 1, answers: [], finished: false, stopped: false, problem: null, ...payload });
const answer = (id: string) => ({ id, value: { value: 1, unit: "", text: null } });
const lastAsked = () => sent.filter(([name]) => name === "check-maker-readings").at(-1)![1] as { tried: string[] };

beforeEach(() => heard.get("update-maker-readings")!({ make: "Buick", model: "Encore", year: 2018, readings: ["a", "b", "c"].map(reading) }));

describe("checking a car again", () => {
  it("goes on where it was stopped, and keeps what it found", () => {
    checkCar();
    expect(lastAsked().tried).toEqual([]);
    progress({ done: 2, answers: [answer("a")], common: [answer("car.gear")] });
    expect(maker.get().check).toMatchObject({ done: 2, first: 1, found: 1 });
    expect(maker.get().values.has("car.gear")).toBe(true);
    progress({ done: 2, finished: true, stopped: true, reached: "everyone", tried: ["1", "2"] });
    expect(maker.get()).toMatchObject({ partial: true, tried: ["1", "2"], reached: "everyone", ended: null });

    checkCar();
    expect(lastAsked()).toEqual({ tried: ["1", "2"], reached: "everyone" });
    progress({ done: 2, total: 2, finished: true, answers: [answer("b")], tried: ["3", "4"] });
    expect([...maker.get().answered!]).toEqual(["a", "b"]);
    expect(maker.get()).toMatchObject({ partial: false, tried: ["1", "2", "3", "4"] });
    expect(maker.get().ended?.check.done).toBe(2);
  });

  it("starts from nothing only when everything was asked again", () => {
    maker.set({ answered: new Set(["a", "b"]), tried: ["1", "2"] });
    checkCar(true);
    expect(lastAsked().tried).toEqual([]);
    progress({ done: 1, finished: true, stopped: true, tried: ["1"] });
    expect([...maker.get().answered!]).toEqual(["a", "b"]);
    expect(maker.get()).toMatchObject({ partial: false, tried: ["1", "2"] });
    checkCar(true);
    progress({ done: 4, finished: true, answers: [answer("c")], tried: ["1", "3"] });
    expect([...maker.get().answered!]).toEqual(["c"]);
    expect(maker.get().tried).toEqual(["1", "3"]);
  });
});

describe("values in blocks", () => {
  const id = "mfr.200-201.2103.24-24";
  const names = () => maker.get().car!.readings.map((one) => one.name);

  it("join the list once the car has answered them", () => {
    checkCar(true);
    progress({ done: 4, answers: [answer("a"), { id, value: { value: 90, unit: "°C", text: null } }] });
    progress({ done: 4, finished: true });
    expect(names()).toEqual(["a", "b", "c", "Temperature, value 2"]);
    expect(maker.get().car!.readings[3].unit).toBe("°C");
    expect(maker.get().answered!.has(id)).toBe(true);
    checkCar(true);
    progress({ done: 4, finished: true, answers: [answer("a")] });
    expect(names()).toEqual(["a", "b", "c"]);
  });
});

describe("who the computers are", () => {
  it("is kept with the car, since a part number doesn't change", () => {
    const saved = vi.spyOn(localStorage, "setItem");
    const part = "mfr.200-201.1A9B.0-0";
    checkCar(true);
    progress({ done: 4, answers: [{ id: part, value: { value: 0, unit: "", text: "07K 906 055 CL" } }] });
    progress({ done: 4, finished: true });
    expect(maker.get().car!.readings.find((one) => one.id === part)).toMatchObject({ name: "Part number", system: "Identification" });
    const stored = JSON.parse(saved.mock.calls.at(-1)![1] as string);
    expect(stored.cars[stored.last].texts).toEqual({ [part]: "07K 906 055 CL" });
    saved.mockRestore();
  });
});

describe("the progress bar", () => {
  it("fills one part and then the other", () => {
    const full = (done: number) => parts({ done, total: 110, first: 10 }).map((part) => part.full);
    expect(full(5)).toEqual([0.5, 0]);
    expect(full(60)).toEqual([1, 0.5]);
    expect(full(110)).toEqual([1, 1]);
    expect(parts({ done: 1, total: 4, first: 4 }).map((part) => part.id)).toEqual(["main"]);
    expect(parts({ done: 1, total: 4, first: 0 }).map((part) => part.id)).toEqual(["rest"]);
  });

  it("says how long it takes once it can tell", () => {
    expect(timeLeft(2, 100, 5000)).toBe("");
    expect(timeLeft(10, 100, 5000)).toBe("About 50 seconds left");
    expect(timeLeft(10, 110, 6000)).toBe("About a minute left");
    expect(timeLeft(50, 550, 25000)).toBe("About 4 minutes left");
    expect(timeLeft(99, 100, 50000)).toBe("A few seconds left");
  });
});
