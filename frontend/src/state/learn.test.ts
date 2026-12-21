import { expect, it } from "vitest";
import { blockReading, setIdents, setLearned } from "./blocks";

/** An engine computer of the 2.5 the engine blocks were seen on. */
const SEEN_ENGINE = { "mfr.200-201.1A9B.0-0": "07K 906 055 CL" };
import { judge, notOverruled, revise, tally, tip, type Series, type Twin, type Verdict } from "./learn";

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

// Block values by computer, block and place, as the backend names them.
const at = (computer: string, block: number, place: number) =>
  `mfr.200-2${computer}.21${block.toString(16).toUpperCase().padStart(2, "0")}.${(place - 1) * 24}-24`;
// Idle and a rev to 2,500, over and over, as the tip asks for in Park.
const revving = (s: number) => (s % 10 < 5 ? 750 : 2500);

it("doesn't call boost pressure at idle the air pressure", () => {
  // Revving in Park builds no boost, so it stays at the air pressure.
  const twins = [
    twin("Barometric pressure", series("kPa", () => 98, 40)),
    twin("Intake manifold pressure", series("kPa", (s) => (revving(s) > 1000 ? 45 : 33), 40)),
  ];
  for (const block of [115, 117, 118, 119]) {
    expect(judge(series("kPa", () => 99.5, 40, 250), twins, at("01", block, 4)).state).not.toBe("named");
  }
  // With no published name it is still the air pressure.
  expect(judge(series("kPa", () => 99.5, 40, 250), twins, at("01", 200, 1))).toMatchObject({ state: "named", name: "Barometric pressure" });
});

it("doesn't call the gearbox's turbine speed the engine speed", () => {
  const twins = [twin("Engine speed", series("RPM", revving, 40))];
  // In Park the turbine turns a little slower than the engine.
  const turbine = series("RPM", (s) => revving(s) * 0.97, 40, 250);
  expect(judge(turbine, twins, at("02", 1, 2)).state).not.toBe("named");
  expect(judge(turbine, twins, at("02", 20, 1)).state).not.toBe("named");
  // Even when it is locked to the engine, unless it is published as such.
  const locked = series("RPM", revving, 40, 250);
  expect(judge(locked, twins, at("02", 1, 2)).state).not.toBe("named");
  expect(judge(locked, twins, at("02", 1, 1))).toMatchObject({ state: "named", name: "Engine speed" });
  // Elsewhere off the engine, only one that keeps close.
  expect(judge(turbine, twins, at("09", 1, 1)).state).not.toBe("named");
  expect(judge(locked, twins, at("09", 1, 1))).toMatchObject({ state: "named", name: "Engine speed" });
});

it("keeps each wheel's speed its own", () => {
  const road = (s: number) => s * 2;
  const twins = [twin("Road speed", series("km/h", road, 40))];
  for (const place of [1, 2, 3, 4]) {
    expect(judge(series("km/h", (s) => road(s) * 1.01, 40, 250), twins, at("03", 1, place)).state).not.toBe("named");
  }
});

it("keeps a published name seen on such a car", () => {
  const pedal = (s: number) => (s % 10 < 5 ? 0 : 40);
  const twins = [twin("Throttle position", series("%", pedal, 40))];
  const block = series("%", pedal, 40, 250);
  setIdents(SEEN_ENGINE);
  // Engine block 1 was seen on a car like this: its third value is the lambda correction.
  expect(judge(block, twins, at("01", 1, 3)).state).not.toBe("named");
  // Block 6 is only published, so the car has the last word.
  expect(judge(block, twins, at("01", 6, 4))).toMatchObject({ state: "named", name: "Throttle position" });
  // On another engine block 1 was never seen, so the car has the last word there too.
  setIdents({ "mfr.200-201.1A9B.0-0": "06A 906 033 HJ" });
  expect(judge(block, twins, at("01", 1, 3))).toMatchObject({ state: "named", name: "Throttle position" });
  setIdents({});
});

it("still learns what keeps to a standard reading", () => {
  const warming = (s: number) => 20 + s * 0.6;
  const cold = twin("Coolant temperature", { unit: "°C", at: Array.from({ length: 60 }, (_, i) => i * 1000), value: Array.from({ length: 60 }, (_, i) => warming(i)) });
  const coolant = { unit: "°C", at: Array.from({ length: 60 }, (_, i) => i * 1000 + 300), value: Array.from({ length: 60 }, (_, i) => warming(i + 0.3) + 0.5) };
  expect(judge(coolant, [cold], at("01", 4, 3))).toMatchObject({ state: "named", name: "Coolant temperature" });

  const engine = [twin("Engine speed", series("RPM", revving, 40))];
  expect(judge(series("RPM", (s) => revving(s) + 15, 40, 250), engine, at("01", 1, 1))).toMatchObject({ state: "named", name: "Engine speed" });

  const road = (s: number) => s * 2;
  const speed = [twin("Road speed", series("km/h", road, 40))];
  expect(judge(series("km/h", road, 40, 250), speed, at("01", 5, 3))).toMatchObject({ state: "named", name: "Road speed" });
  expect(judge(series("km/h", road, 40, 250), speed, at("17", 1, 1))).toMatchObject({ state: "named", name: "Road speed" });
});

it("withdraws a name learned in an earlier session once the car shows otherwise", () => {
  const twins = [twin("Engine speed", series("RPM", revving, 40))];
  const earlier = { name: "Engine speed", twin: "Engine speed" };
  // An idle target: it stays put while the engine revs.
  const idle = series("RPM", () => 720, 40, 250);
  const verdict = judge(idle, twins);
  expect(verdict.state).toBe("none");
  expect(revise(earlier, verdict, idle, twins)).toBeUndefined();
  // One that still agrees keeps it.
  const same = series("RPM", revving, 40, 250);
  expect(revise(earlier, judge(same, twins), same, twins)).toBe(earlier);
  expect(revise(earlier, { state: "waiting" }, idle, twins)).toBe(earlier);
});

it("drops kept names a published one stands against", () => {
  setIdents(SEEN_ENGINE);
  const kept = {
    [at("01", 115, 4)]: { name: "Barometric pressure", twin: "x" },
    [at("03", 1, 1)]: { name: "Road speed", twin: "x" },
    [at("02", 1, 2)]: { name: "Engine speed", twin: "x" },
    [at("01", 1, 3)]: { name: "Throttle position", twin: "x" },
    [at("01", 1, 1)]: { name: "Engine speed", twin: "x" },
    [at("01", 2, 4)]: { name: "Air mass", twin: "x" },
  };
  expect(Object.keys(notOverruled(kept))).toEqual([at("01", 1, 1), at("01", 2, 4)]);
  setIdents({});
});
