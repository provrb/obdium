// Learning names: the backend reads the car's blocks over and over, next to
// standard readings (backend/src/bridge/learn.rs). A block value that keeps
// to one standard reading while that reading changes is the same thing, and
// takes its name. Names learned are kept for the car, and only ever named
// from what that car did.

import { createStore } from "../lib/store";
import { emit, listen } from "../tauri";
import { isMeasured as isBlock, kindOf, setLearned } from "./blocks";

// ------------------------------------------------------------ the twins

/** What a standard reading is called once it names a block value, and so
 *  what kind of value it must be. Keyed by the card name the backend sends. */
const TWINS: Record<string, string> = {
  "Engine Speed": "Engine speed",
  "Vehicle Speed": "Road speed",
  "Throttle Pos.": "Throttle position",
  "Engine Load": "Engine load",
  "Coolant Temp.": "Coolant temperature",
  "Intake Air Temp.": "Intake air temperature",
  "MAF Airflow Rate": "Air mass",
  "Timing Advance": "Ignition timing",
  "Short Term Fuel Trim (Bank 1)": "Short-term fuel trim",
  "Long Term Fuel Trim (Bank 1)": "Long-term fuel trim",
  "Control Module Voltage": "Supply voltage",
  "Intake Manifold Abs. Pressure": "Intake manifold pressure",
  "Absolute Barometric Pressure": "Barometric pressure",
  "O2 Sensor (1) Voltage (1)": "Oxygen sensor, upstream",
  "O2 Sensor (2) Voltage (1)": "Oxygen sensor, downstream",
  "O2 Sensor (1) Lambda": "Oxygen sensor lambda, upstream",
  "Wideband O2 Sensor (1) Lambda": "Oxygen sensor lambda, upstream",
  "Commanded Lambda": "Lambda, wanted",
  "Absolute Load": "Absolute load",
  "Relative Throttle Pos.": "Throttle position (relative)",
  "Abs. Throttle Pos. (B)": "Throttle position, sensor 2",
  "Accelerator Pedal Pos. (D)": "Accelerator pedal, sensor 1",
  "Accelerator Pedal Pos. (E)": "Accelerator pedal, sensor 2",
  "Ambient Air Temp.": "Outside temperature",
  "Fuel Tank Level": "Fuel level",
  "Engine Oil Temp. (Mode 01)": "Oil temperature",
  "Commanded EVAP Purge": "EVAP purge",
  "Catalyst Temp. (Bank 1: Sensor 1)": "Catalytic converter temperature",
};

/** Those that hardly change, so a match counts without them changing. Only
 *  if nothing else matches as well. */
const STEADY = new Set(["Barometric pressure", "Outside temperature", "Supply voltage"]);

/** How close counts as the same, in the unit shown. Some in proportion. */
function tolerance(kind: string, unit: string, value: number): number {
  const of = (least: number, share: number) => Math.max(least, Math.abs(value) * share);
  switch (kind) {
    case "Speed":
      return of(60, 0.04);
    case "Road speed":
      return of(unit === "mph" ? 2 : 3, 0.04);
    case "Temperature":
      return unit === "°F" ? 4.5 : 2.5;
    case "Percentage":
      return of(2.5, 0.05);
    case "Voltage":
      return of(0.06, 0.04);
    case "Air flow":
      return of(1, 0.06);
    case "Angle":
      return 2;
    case "Pressure":
      return unit === "psi" || unit === "PSI" ? of(0.4, 0.03) : unit === "bar" ? of(0.03, 0.03) : of(3, 0.03);
    case "Number":
      return of(0.03, 0.03);
    default:
      return of(1, 0.05);
  }
}

/** How far apart in time two readings can be and still be compared. */
const gapFor = (kind: string) => (kind === "Temperature" || kind === "Pressure" ? 30_000 : kind === "Voltage" ? 4_000 : 1_500);

const kind = (unit: string) => {
  const k = kindOf(unit);
  return k === "Plain" ? "Number" : k;
};

// ---------------------------------------------------------- the matching

export interface Series {
  at: number[];
  value: number[];
  unit: string;
}

export interface Twin {
  id: string;
  name: string;
  series: Series;
}

export type Verdict =
  /** Learned: kept to one standard reading while it changed. */
  | { state: "named"; name: string; twin: string; pairs: number }
  /** Agrees with these so far, but they haven't changed enough to tell. */
  | { state: "maybe"; names: string[]; twin: string }
  /** It changed, and nothing standard changed with it. */
  | { state: "none" }
  /** Not enough seen yet. */
  | { state: "waiting" };

/** The twin's value at `at`, between the readings either side. None while
 *  it was changing by more than `still` then: a block read at that moment
 *  could have caught any value in between. */
function valueAt(series: Series, at: number, gap: number, still: (value: number) => number): number | null {
  const { at: times, value } = series;
  let high = times.findIndex((time) => time >= at);
  if (high === -1) high = times.length;
  const before = high - 1;
  const near = (index: number) => index >= 0 && index < times.length && Math.abs(times[index] - at) <= gap;
  if (near(before) && near(high)) {
    if (Math.abs(value[high] - value[before]) > still(value[before])) return null;
    const span = times[high] - times[before];
    return span === 0 ? value[high] : value[before] + ((value[high] - value[before]) * (at - times[before])) / span;
  }
  if (near(before)) return value[before];
  if (near(high)) return value[high];
  return null;
}

interface Fit {
  twin: Twin;
  pairs: number;
  /** Share of pairs within tolerance */
  hits: number;
  /** The twin changed by several tolerances, and the value kept up */
  moved: boolean;
  /** The twin changed by several tolerances while compared, kept up or not */
  swung: boolean;
}

function fit(block: Series, twin: Twin, kindOfBoth: string): Fit {
  const gap = gapFor(kindOfBoth);
  let pairs = 0;
  let hits = 0;
  // Over the pairs that agreed: a value that only agrees at idle hasn't
  // shown it follows the twin.
  let low = Infinity;
  let high = -Infinity;
  let widest = 0;
  let everLow = Infinity;
  let everHigh = -Infinity;
  block.at.forEach((at, index) => {
    const theirs = valueAt(twin.series, at, gap, (value) => tolerance(kindOfBoth, block.unit, value));
    if (theirs === null) return;
    const allowed = tolerance(kindOfBoth, block.unit, theirs);
    pairs++;
    everLow = Math.min(everLow, theirs);
    everHigh = Math.max(everHigh, theirs);
    if (Math.abs(block.value[index] - theirs) > allowed) return;
    hits++;
    low = Math.min(low, theirs);
    high = Math.max(high, theirs);
    widest = Math.max(widest, allowed);
  });
  const least = tolerance(kindOfBoth, block.unit, everLow);
  return {
    twin,
    pairs,
    hits: pairs ? hits / pairs : 0,
    moved: hits > 0 && high - low >= 4 * widest,
    swung: pairs > 0 && everHigh - everLow >= 4 * least,
  };
}

/** Enough agreement to count: almost all of it. */
const AGREES = 0.9;
const ENOUGH = 6;

function spread(series: Series) {
  return series.value.length ? Math.max(...series.value) - Math.min(...series.value) : 0;
}

/** What a block value is, from what it and the standard readings did. */
export function judge(block: Series, twins: Twin[]): Verdict {
  const mine = kind(block.unit);
  if (!mine) return { state: "none" };
  const fits = twins
    .filter((twin) => kind(twin.series.unit) === mine)
    .map((twin) => fit(block, twin, mine))
    .filter((one) => one.pairs > 0);
  const agree = fits.filter((one) => one.pairs >= ENOUGH && one.hits >= AGREES);
  const moved = agree.filter((one) => one.moved).sort((a, b) => b.hits - a.hits);
  if (moved.length) {
    const [best, next] = moved;
    // Two that changed together can't be told apart, unless one is clearly
    // better, or they are one reading under two ids.
    if (!next || best.hits - next.hits >= 0.05 || best.twin.name === next.twin.name) {
      return { state: "named", name: best.twin.name, twin: best.twin.id, pairs: best.pairs };
    }
    return { state: "maybe", names: unique(moved.map((one) => one.twin.name)), twin: best.twin.id };
  }
  const steady = agree.filter((one) => STEADY.has(one.twin.name));
  if (steady.length === 1 && agree.length === 1 && steady[0].pairs >= 2 * ENOUGH) {
    return { state: "named", name: steady[0].twin.name, twin: steady[0].twin.id, pairs: steady[0].pairs };
  }
  if (agree.length) {
    const best = agree.sort((a, b) => b.hits - a.hits)[0];
    return { state: "maybe", names: unique(agree.map((one) => one.twin.name)), twin: best.twin.id };
  }
  // A twin is ruled out once one of the two moved and they parted ways. It
  // is none of them once all are ruled out, there are none of its kind, or
  // a good while has passed without any agreeing.
  const mineMoved = spread(block) >= 4 * tolerance(mine, block.unit, block.value[0] ?? 0);
  const ruledOut = (one: Fit) => one.pairs >= ENOUGH && one.hits < AGREES && (one.swung || mineMoved);
  const seen = block.value.length;
  if (seen >= 2 * ENOUGH && (fits.every(ruledOut) || seen >= 5 * ENOUGH)) return { state: "none" };
  return { state: "waiting" };
}

const unique = (names: string[]) => [...new Set(names)];

/** What to do next to settle what is left, if anything helps. */
export function tip(verdicts: Map<string, Verdict>, units: Map<string, string>, twins: Twin[]): string {
  const waiting = [...verdicts].filter(([, v]) => v.state === "maybe" || v.state === "waiting");
  if (waiting.length === 0) return "";
  const kinds = new Set(waiting.map(([id]) => kind(units.get(id) ?? "")));
  const range = (name: string) => {
    const twin = twins.find((one) => one.name === name);
    return twin ? spread(twin.series) : 0;
  };
  const rpm = range("Engine speed");
  if ((kinds.has("Speed") || kinds.has("Percentage") || kinds.has("Air flow") || kinds.has("Angle")) && rpm < 1200) {
    return "With the car in Park, have someone rev the engine to about 2,500 RPM for a few seconds, a few times.";
  }
  if (kinds.has("Road speed") && range("Road speed") < 15) return "Values that need the car moving will settle on your next drive. Leave learning on.";
  if (kinds.has("Temperature")) return "Temperatures settle as the engine warms up. Starting from cold names them fastest.";
  return "Leave the engine running. Names appear as each one is settled.";
}

// ------------------------------------------------------------ the store

export interface Learned {
  name: string;
  /** The standard reading it matched */
  twin: string;
}

interface Session {
  started: number;
  rounds: number;
  /** How many block values are being learned */
  total: number;
  /** Blocks still being read: those with a value not settled yet */
  reading: number;
}

export const learning = createStore({
  /** Null when not learning. */
  session: null as Session | null,
  /** What each block value seems to be so far, this session. */
  verdicts: new Map<string, Verdict>(),
  /** Kept for the car: block reading id -> name. */
  learned: {} as Record<string, Learned>,
  /** Said when learning ended for a reason. */
  problem: null as string | null,
  /** The last session's result, shown until the next. */
  last: null as { named: number; minutes: number } | null,
  tip: "",
});

const KEY = "obdium.learnedNames";
let car = "";

function stored(): Record<string, Record<string, Learned>> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") ?? {};
  } catch {
    return {};
  }
}

function keep() {
  const all = stored();
  all[car] = learning.get().learned;
  try {
    localStorage.setItem(KEY, JSON.stringify(all));
  } catch {
    // Learned again next time.
  }
}

/** Which car the names are for. Called by maker.ts when the car changes. */
export function forCar(key: string) {
  if (key === car) return;
  car = key;
  const learned = stored()[key] ?? {};
  learning.set({ learned, verdicts: new Map(), last: null });
  setLearned(nameMap(learned));
}

const nameMap = (learned: Record<string, Learned>) => Object.fromEntries(Object.entries(learned).map(([id, one]) => [id, one.name]));

let changed: (() => void) | null = null;
/** Called once names change, to rename what is on screen. */
export function onNamesChanged(run: () => void) {
  changed = run;
}

type Latest = Map<string, { value: number; unit: string }>;
let showValues: ((latest: Latest) => void) | null = null;
/** Called with the latest value of each block value read, to show them. */
export function onValues(run: (latest: Latest) => void) {
  showValues = run;
}

/** Forgets what was learned for this car. */
export function forgetLearned() {
  learning.set({ learned: {}, verdicts: new Map(), last: null });
  keep();
  setLearned({});
  changed?.();
}

// The samples of this session.
let blocks = new Map<string, Series>();
let twins = new Map<string, Twin>();
let names = new Map<string, string>();
let units = new Map<string, string>();
/** The block values the backend is still asked to read. */
let wanted: string[] = [];

/** Starts learning the block values in `ids`: those the car answered. */
export function startLearning(ids: string[]) {
  if (learning.get().session) return;
  const learnable = ids.filter(isBlock);
  blocks = new Map();
  twins = new Map();
  names = new Map();
  units = new Map();
  wanted = learnable;
  thisSession = new Set();
  learning.set({
    session: { started: Date.now(), rounds: 0, total: learnable.length, reading: blockCount(learnable) },
    verdicts: new Map(learnable.map((id) => [id, { state: "waiting" } as Verdict])),
    problem: null,
    last: null,
    tip: "Reading every block once. Names start appearing in the first minute.",
  });
  heard = false;
  emit("learn-names", { ids: learnable });
  // The backend says something within a second or two, if it started at all.
  setTimeout(() => {
    if (!heard && learning.get().session) {
      learning.set({ session: null, problem: "Learning couldn't start. Check the connection, then try again.", tip: "" });
    }
  }, 6000);
}

let heard = false;
/** Names learned in this session, so far: what the summary counts. */
let thisSession = new Set<string>();

/** A block is read whole, so these are what decide what is read. */
const blockOf = (id: string) => id.replace(/\.\d+-24$/, "");
const blockCount = (ids: string[]) => new Set(ids.map(blockOf)).size;

export function stopLearning() {
  emit("stop-learn");
}

const KEEP = 400;
const push = (series: Series, at: number, value: number) => {
  series.at.push(at);
  series.value.push(value);
  if (series.at.length > KEEP) {
    series.at.shift();
    series.value.shift();
  }
};

interface Progress {
  samples: { id: string; value: number; unit: string; at: number }[];
  rounds: number;
  names: [string, string][];
  finished: boolean;
  problem: string | null;
}

let lastJudged = 0;

listen<Progress>("learn-progress", ({ samples, rounds, names: told, finished, problem }) => {
  const { session } = learning.get();
  if (!session) return;
  heard = true;
  for (const [id, card] of told) if (TWINS[card]) names.set(id, TWINS[card]);
  for (const { id, value, unit, at } of samples) {
    if (isBlock(id)) {
      units.set(id, unit);
      let series = blocks.get(id);
      if (!series || series.unit !== unit) blocks.set(id, (series = { at: [], value: [], unit }));
      push(series, at, value);
    } else if (names.has(id)) {
      let twin = twins.get(id);
      if (!twin || twin.series.unit !== unit) twins.set(id, (twin = { id, name: names.get(id)!, series: { at: [], value: [], unit } }));
      push(twin.series, at, value);
    }
  }
  for (const { id, value, unit } of samples) if (isBlock(id)) latest.set(id, { value, unit });
  // Judging all of them takes a moment, so not for every sample.
  const now = Date.now();
  if (finished || now - lastJudged > 700) {
    lastJudged = now;
    judgeAll();
    showValues?.(latest);
    latest = new Map();
  }
  if (finished) {
    learning.set({
      session: null,
      problem,
      last: { named: thisSession.size, minutes: Math.max(1, Math.round((now - session.started) / 60_000)) },
      tip: "",
    });
  } else if (rounds !== session.rounds) {
    learning.set({ session: { ...learning.get().session!, rounds } });
  }
});

let latest: Latest = new Map();

function judgeAll() {
  const { learned } = learning.get();
  const all = [...twins.values()];
  const verdicts = new Map(learning.get().verdicts);
  let renamed = false;
  const next = { ...learned };
  for (const [id, series] of blocks) {
    const verdict = judge(series, all);
    verdicts.set(id, verdict);
    if (verdict.state === "named" && next[id]?.name !== verdict.name) {
      next[id] = { name: verdict.name, twin: verdict.twin };
      thisSession.add(id);
      renamed = true;
    } else if (verdict.state === "none" && thisSession.has(id) && contradicts(series, all, next[id].twin)) {
      // Learned earlier this session, then the car clearly showed otherwise.
      delete next[id];
      thisSession.delete(id);
      renamed = true;
    }
  }
  // Settled ones aren't read again, so each round is quicker. A block stays
  // while any of its values is unsettled.
  const open = new Set(
    wanted.filter((id) => !["named", "none"].includes(verdicts.get(id)?.state ?? "")).map(blockOf),
  );
  const reread = wanted.filter((id) => open.has(blockOf(id)));
  if (reread.length !== wanted.length) {
    wanted = reread;
    emit("learn-wanted", { ids: wanted });
  }
  const session = learning.get().session;
  learning.set({
    verdicts,
    tip: tip(verdicts, units, all),
    ...(session ? { session: { ...session, reading: open.size } } : {}),
    ...(renamed ? { learned: next } : {}),
  });
  if (renamed) {
    keep();
    setLearned(nameMap(next));
    changed?.();
  }
}

/** Whether a value has mostly stopped agreeing with the twin it was named
 *  after: not a slip at a moment of change, but most of the time. */
function contradicts(block: Series, all: Twin[], twinId: string) {
  const twin = all.find((one) => one.id === twinId);
  const mine = kind(block.unit);
  if (!twin || !mine) return false;
  const result = fit(block, twin, mine);
  return result.pairs >= 2 * ENOUGH && result.hits < 0.6;
}

/** Counts for the bar: learned, waiting on the car to change, and the rest. */
export function tally(verdicts: Map<string, Verdict>) {
  let named = 0;
  let maybe = 0;
  let none = 0;
  for (const verdict of verdicts.values()) {
    if (verdict.state === "named") named++;
    else if (verdict.state === "maybe") maybe++;
    else if (verdict.state === "none") none++;
  }
  return { named, maybe, none, waiting: verdicts.size - named - maybe - none };
}
