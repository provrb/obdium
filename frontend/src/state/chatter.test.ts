import { afterEach, describe, expect, it, vi } from "vitest";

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
const { askedLine, heardLine, heard, wait, nextUp, chatter, KEPT, PAUSE, HOLD } = await import("./chatter");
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
  const who: Said = { to: "01", ask: "who", outcome: "answered", text: "07K 906 055 CL" };
  const quiet = (block: number): Said => ({ to: "17", ask: "block", block, outcome: "silent" });
  const progress = (payload: object) =>
    hear("maker-check", { done: 1, total: 4, first: 1, answers: [], finished: false, stopped: false, problem: null, ...payload });
  const shown = () => chatter.get().lines.map((line) => [line.speaker, line.asked, line.answered ? line.heard : "…"]);
  afterEach(() => vi.useRealTimers());

  it("plays one exchange at a time, with a beat before each answer", () => {
    vi.useFakeTimers();
    hear("update-maker-readings", { make: "Volkswagen", model: "Golf", year: 2010, readings: [] });
    progress({ said: who });
    // Nothing is said outside a check.
    expect(chatter.get().lines).toEqual([]);

    checkCar();
    progress({ said: who });
    expect(shown()).toEqual([["Engine", "Engine, who are you?", "…"]]);
    vi.advanceTimersByTime(PAUSE);
    expect(shown()).toEqual([["Engine", "Engine, who are you?", "07K 906 055 CL"]]);
    expect(chatter.get().lines[0].exact).toBe(true);

    // What comes meanwhile waits, and only the last of it is played.
    progress({ said: quiet(1) });
    progress({ said: quiet(2) });
    vi.advanceTimersByTime(HOLD);
    expect(shown()).toEqual([
      ["Engine", "Engine, who are you?", "07K 906 055 CL"],
      ["Instruments", "Instruments, block 2?", "…"],
    ]);
    vi.advanceTimersByTime(PAUSE);
    expect(shown().at(-1)).toEqual(["Instruments", "Instruments, block 2?", "(no answer)"]);

    progress({ done: 4, total: 4, finished: true });
    expect(maker.get().check).toBe(null);
    checkCar();
    expect(chatter.get().lines).toEqual([]);
  });

  it("plays all that computers say about themselves, in turn, and the latest of the rest", () => {
    const faults: Said = { to: "01", ask: "faults", outcome: "answered", text: "None stored" };
    let waiting = { telling: [] as Said[], latest: null as Said | null };
    for (const said of [quiet(1), who, quiet(2), faults, quiet(3)]) waiting = wait(waiting, said);
    const played: Said[] = [];
    for (let [next, rest] = nextUp(waiting); next; [next, rest] = nextUp(rest)) played.push(next);
    expect(played).toEqual([who, faults, quiet(3)]);
  });
});
