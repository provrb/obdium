import { describe, expect, it, vi } from "vitest";

const { heard: listeners } = vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem() {}, removeItem() {} });
  vi.stubGlobal("requestAnimationFrame", () => 1);
  vi.stubGlobal("document", { addEventListener() {}, removeEventListener() {} });
  vi.stubGlobal("window", globalThis);
  return { heard: new Map<string, ((payload: unknown) => void)[]>() };
});
vi.mock("../tauri", () => ({
  listen: (name: string, run: (payload: unknown) => void) => listeners.set(name, [...(listeners.get(name) ?? []), run]),
  emit() {},
  invoke: async () => null,
  appWindow: () => ({ close() {} }),
}));
const { askedLine, heardLine, heard, chatter, KEPT } = await import("./chatter");
const { checkCar, maker } = await import("./maker");
type Said = import("./chatter").Said;

const tire = { id: "t", name: "Front left tire pressure", system: "Tires", unit: "bar", decimals: 2, low: 0, high: 5, states: null, confidence: "confirmed", technical: "750 22 2A01", request: 0 };
const hear = (name: string, payload: unknown) => listeners.get(name)!.forEach((run) => run(payload));

describe("what OBDium says", () => {
  it("names the computer and asks in plain words", () => {
    expect(askedLine({ to: "01", ask: "who", outcome: "answered" })).toBe("Engine, who are you?");
    expect(askedLine({ to: "03", ask: "faults", outcome: "answered" })).toBe("Brakes & stability, any faults?");
    expect(askedLine({ to: "17", ask: "block", block: 3, outcome: "silent" })).toBe("Instruments, block 3?");
    expect(askedLine({ to: "7E0", ask: "reading", reading: "Engine oil temperature", outcome: "answered" })).toBe("Engine, oil temperature?");
    expect(askedLine({ to: "7E1", ask: "reading", reading: "ABS pump state", outcome: "answered" })).toBe("Transmission, ABS pump state?");
    expect(askedLine({ to: "7A4", ask: "who", outcome: "silent" })).toBe("Computer 7A4, who are you?");
  });

  it("names a computer the app doesn't know by what its readings are about", () => {
    hear("update-maker-readings", { make: "Volkswagen", model: "Golf", year: 2010, readings: [tire] });
    expect(askedLine({ to: "750", ask: "reading", reading: "Front left tire pressure", outcome: "answered" })).toBe("Tires, front left tire pressure?");
  });

  it("gives the car's reply, with text only where there is some", () => {
    expect(heardLine({ to: "01", ask: "who", outcome: "answered", text: "07K 906 055 CL" })).toBe("07K 906 055 CL");
    expect(heardLine({ to: "03", ask: "faults", outcome: "answered", text: "None stored" })).toBe("None stored");
    expect(heardLine({ to: "7E0", ask: "reading", reading: "Oil pressure", outcome: "answered" })).toBe("Here it is");
    expect(heardLine({ to: "7E0", ask: "reading", reading: "Oil pressure", outcome: "refused" })).toBe("Don't have that");
    expect(heardLine({ to: "17", ask: "who", outcome: "silent" })).toBe("(no answer)");
  });

  it("keeps only the last few, the newest last", () => {
    let lines: ReturnType<typeof heard> = [];
    for (let block = 1; block <= KEPT + 2; block++) lines = heard(lines, { to: "01", ask: "block", block, outcome: "answered" });
    expect(lines.length).toBe(KEPT);
    expect(lines.at(-1)!.asked).toBe(`Engine, block ${KEPT + 2}?`);
    expect(new Set(lines.map((line) => line.id)).size).toBe(KEPT);
  });
});

describe("during a check", () => {
  const said: Said = { to: "01", ask: "who", outcome: "answered", text: "07K 906 055 CL" };
  const progress = (payload: object) =>
    hear("maker-check", { done: 1, total: 4, first: 1, answers: [], finished: false, stopped: false, problem: null, ...payload });

  it("hears each request, and starts afresh with the next check", () => {
    hear("update-maker-readings", { make: "Volkswagen", model: "Golf", year: 2010, readings: [] });
    progress({ said });
    // Nothing is said outside a check.
    expect(chatter.get().lines).toEqual([]);

    checkCar();
    progress({ said });
    progress({ said: { to: "17", ask: "faults", outcome: "silent" } });
    progress({});
    expect(chatter.get().lines.map((line) => [line.asked, line.heard, line.exact])).toEqual([
      ["Engine, who are you?", "07K 906 055 CL", true],
      ["Instruments, any faults?", "(no answer)", false],
    ]);

    progress({ done: 4, total: 4, finished: true });
    expect(maker.get().check).toBe(null);
    checkCar();
    expect(chatter.get().lines).toEqual([]);
  });
});
