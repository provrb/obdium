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
const { askedLine, heardLine, heard, wait, nextUp, chatter, KEPT, PAUSE, HOLD, SILENT, REFUSED, HERE, WHO, CLEAR, FOUND } = await import("./chatter");
const { noisy } = await import("../components/CheckChatter");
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

  it("gives the car's reply in its own words, around what it said", () => {
    const part = heardLine({ to: "01", ask: "who", outcome: "answered", text: "07K 906 055 CL" }, 1);
    expect(part).toEqual({ lead: WHO[1], heard: "07K 906 055 CL", exact: true });
    expect(heardLine({ to: "01", ask: "faults", outcome: "answered", text: "2 faults: P0300, 00285" }, 2)).toEqual({ lead: FOUND[2], heard: "2 faults: P0300, 00285", exact: true });
    expect(CLEAR).toContain(heardLine({ to: "03", ask: "faults", outcome: "answered", text: "None stored" }, 5).heard);
    // Words of its own say nothing it didn't.
    for (let seed = 0; seed < 6; seed++) {
      expect(HERE).toContain(heardLine({ to: "7E0", ask: "reading", reading: "Oil pressure", outcome: "answered" }, seed).heard);
      expect(REFUSED).toContain(heardLine({ to: "7E0", ask: "reading", outcome: "refused" }, seed).heard);
      expect(SILENT).toContain(heardLine({ to: "17", ask: "who", outcome: "silent" }, seed).heard);
    }
    // A long check doesn't say the same thing every time, but silence is just that.
    expect(new Set([0, 1, 2].map((seed) => heardLine({ to: "7E0", ask: "reading", outcome: "refused" }, seed).heard)).size).toBe(3);
    expect(heardLine({ to: "17", ask: "who", outcome: "silent" }, 2).heard).toBe("(no answer)");
  });

  it("says hello again to a computer that went quiet", () => {
    const [quietOne] = heard([], { to: "17", ask: "who", outcome: "silent" });
    expect(askedLine({ to: "17", ask: "block", block: 1, outcome: "silent" }, quietOne)).toBe("Hello? Instruments, block 1?");
    expect(askedLine({ to: "01", ask: "block", block: 1, outcome: "silent" }, quietOne)).toBe("Engine, block 1?");
  });

  it("comes in as line noise that settles left to right", () => {
    const text = "07K 906 055 CL";
    expect(noisy(text, text.length)).toBe(text);
    const half = noisy(text, 4, () => 0);
    expect(half.slice(0, 4)).toBe("07K ");
    expect(half.length).toBe(text.length);
    // Spaces stay, so the shape of it is there from the start.
    expect([...noisy(text, 0)].map((c) => c === " ")).toEqual([...text].map((c) => c === " "));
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
  const lastSaid = () => chatter.get().lines.at(-1)!;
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
    expect(lastSaid().exact).toBe(true);
    expect(WHO).toContain(lastSaid().lead);

    // What comes meanwhile waits, and only the last of it is played.
    progress({ said: quiet(1) });
    progress({ said: quiet(2) });
    vi.advanceTimersByTime(HOLD);
    expect(shown()).toEqual([
      ["Engine", "Engine, who are you?", "07K 906 055 CL"],
      ["Instruments", "Instruments, block 2?", "…"],
    ]);
    vi.advanceTimersByTime(PAUSE);
    expect(shown().at(-1)!.slice(0, 2)).toEqual(["Instruments", "Instruments, block 2?"]);
    expect(SILENT).toContain(lastSaid().heard);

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
