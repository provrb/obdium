import { expect, it } from "vitest";
import { blockReading, setLearned } from "./blocks";
import { judge, tally, tip, type Series, type Twin, type Verdict } from "./learn";

/** Samples every half second, from a function of the second. */
const series = (unit: string, of: (second: number) => number, count = 20, offset = 0): Series => ({
  at: Array.from({ length: count }, (_, i) => i * 500 + offset),
  value: Array.from({ length: count }, (_, i) => of((i * 500 + offset) / 1000)),
  unit,
});
const twin = (name: string, s: Series): Twin => ({ id: name, name, series: s });

// Idle, then a rev to 2,500 and back.
const rpm = (s: number) => (s < 4 ? 750 : s < 7 ? 2500 : 760);

it("names a value that keeps to a standard reading while it changes", () => {
  const twins = [twin("Engine speed", series("RPM", rpm)), twin("Road speed", series("km/h", () => 0))];
  // Read a quarter second after the standard reading, a little off.
  const verdict = judge(series("RPM", (s) => rpm(s) + 20, 20, 250), twins);
  expect(verdict).toMatchObject({ state: "named", name: "Engine speed" });
});

it("doesn't name one that only agrees while nothing changes", () => {
  const twins = [twin("Coolant temperature", series("°C", () => 90)), twin("Intake air temperature", series("°C", () => 31))];
  expect(judge(series("°C", () => 90), twins)).toEqual({ state: "maybe", names: ["Coolant temperature"], twin: "Coolant temperature" });
});

it("names a steady one when nothing else is close", () => {
  const twins = [twin("Barometric pressure", series("kPa", () => 98)), twin("Intake manifold pressure", series("kPa", () => 33))];
  expect(judge(series("kPa", () => 98.6), twins)).toMatchObject({ state: "named", name: "Barometric pressure" });
});

it("gives up on one that changes on its own", () => {
  const twins = [twin("Engine speed", series("RPM", rpm))];
  // An idle target that stays put while the engine revs
  expect(judge(series("RPM", () => 720), twins).state).toBe("none");
  // A kind no standard reading has
  expect(judge(series("A", (s) => 0.4 + s / 10), twins).state).toBe("none");
});

it("waits while there is too little to go on", () => {
  const twins = [twin("Engine speed", series("RPM", rpm))];
  expect(judge(series("RPM", rpm, 3), twins).state).toBe("waiting");
});

it("can't tell apart two that change together", () => {
  const pedal = (s: number) => (s < 5 ? 0 : 40);
  const twins = [twin("Accelerator pedal, sensor 1", series("%", pedal)), twin("Throttle position", series("%", (s) => pedal(s) * 0.98))];
  const verdict = judge(series("%", pedal), twins);
  expect(verdict.state).toBe("maybe");
});

it("says what to do to settle what is left", () => {
  const units = new Map([["a", "RPM"]]);
  const verdicts = new Map<string, Verdict>([["a", { state: "maybe", names: ["Engine speed"], twin: "x" }]]);
  expect(tip(verdicts, units, [twin("Engine speed", series("RPM", () => 750))])).toMatch(/rev the engine/);
  expect(tip(new Map([["a", { state: "named", name: "x", twin: "x", pairs: 9 }]]), units, [])).toBe("");
  expect(tally(verdicts)).toEqual({ named: 0, maybe: 1, none: 0, waiting: 0 });
});

it("puts a learned name before a published one", () => {
  const id = "mfr.200-201.2103.24-24";
  expect(blockReading(id, "g/s")).toMatchObject({ name: "Intake air mass", confidence: "other-model" });
  setLearned({ [id]: "Air mass" });
  expect(blockReading(id, "g/s")).toMatchObject({ name: "Air mass", confidence: "learned" });
  setLearned({});
});

it("doesn't hold a moment of change against a value", () => {
  // The standard reading is read every 1.5 s, so it is mid-rev between two of them.
  const twins = [twin("Engine speed", { at: [0, 1500, 3000, 4500, 6000, 7500, 9000, 10500], value: [750, 750, 750, 2500, 2500, 760, 760, 760], unit: "RPM" })];
  const block = series("RPM", rpm, 20, 100);
  expect(judge(block, twins)).toMatchObject({ state: "named", name: "Engine speed" });
});

it("doesn't name one that only agrees at idle", () => {
  // Revved for two seconds in every ten: an idle target agrees most of the time.
  const revs = (s: number) => (s % 10 >= 5 && s % 10 < 7 ? 2500 : 750);
  const twins = [twin("Engine speed", series("RPM", revs, 40))];
  expect(judge(series("RPM", () => 720, 40), twins).state).toBe("none");
  // One blip too short to compare with proves nothing either way.
  const blip = [twin("Engine speed", series("RPM", (s) => (Math.floor(s * 2) % 10 === 5 ? 2500 : 750), 40))];
  expect(judge(series("RPM", () => 720, 40), blip).state).toBe("maybe");
});
