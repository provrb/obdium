// Learning names: the backend reads the car's blocks over and over, next to
// standard readings (backend/src/bridge/learn.rs). A block value that keeps
// to one standard reading while that reading changes is the same thing, and
// takes its name. Names learned are kept for the car, and only ever named
// from what that car did. A published name still wins, unless nobody checked
// it on a car like this one.

import { createStore } from "../lib/store";
import { emit, listen } from "../tauri";
import { isMeasured as isBlock, kindOf, publishedOf, setLearned } from "./blocks";

// ------------------------------------------------------------ the twins

/** What a standard reading is called once it names a block value, and what
 *  kind of value that is. Keyed by the card name the backend sends. */
const TWINS: Record<string, [string, string]> = {
  "Engine Speed": ["Engine speed", "Speed"],
  "Vehicle Speed": ["Road speed", "Road speed"],
  "Throttle Pos.": ["Throttle position", "Percentage"],
  "Engine Load": ["Engine load", "Percentage"],
  "Coolant Temp.": ["Coolant temperature", "Temperature"],
  "Intake Air Temp.": ["Intake air temperature", "Temperature"],
  "MAF Airflow Rate": ["Air mass", "Air flow"],
  "Timing Advance": ["Ignition timing", "Angle"],
  "Short Term Fuel Trim (Bank 1)": ["Short-term fuel trim", "Percentage"],
  "Long Term Fuel Trim (Bank 1)": ["Long-term fuel trim", "Percentage"],
  "Control Module Voltage": ["Supply voltage", "Voltage"],
  "Intake Manifold Abs. Pressure": ["Intake manifold pressure", "Pressure"],
  "Absolute Barometric Pressure": ["Barometric pressure", "Pressure"],
  "O2 Sensor (1) Voltage (1)": ["Oxygen sensor, upstream", "Voltage"],
  "O2 Sensor (2) Voltage (1)": ["Oxygen sensor, downstream", "Voltage"],
  "O2 Sensor (1) Lambda": ["Oxygen sensor lambda, upstream", "Plain"],
  "Wideband O2 Sensor (1) Lambda": ["Oxygen sensor lambda, upstream", "Plain"],
  "Commanded Lambda": ["Lambda, wanted", "Plain"],
  "Absolute Load": ["Absolute load", "Percentage"],
  "Relative Throttle Pos.": ["Throttle position (relative)", "Percentage"],
  "Abs. Throttle Pos. (B)": ["Throttle position, sensor 2", "Percentage"],
  "Accelerator Pedal Pos. (D)": ["Accelerator pedal, sensor 1", "Percentage"],
  "Accelerator Pedal Pos. (E)": ["Accelerator pedal, sensor 2", "Percentage"],
  "Ambient Air Temp.": ["Outside temperature", "Temperature"],
  "Fuel Tank Level": ["Fuel level", "Percentage"],
  "Engine Oil Temp. (Mode 01)": ["Oil temperature", "Temperature"],
  "Commanded EVAP Purge": ["EVAP purge", "Percentage"],
  "Catalyst Temp. (Bank 1: Sensor 1)": ["Catalytic converter temperature", "Temperature"],
};
const KIND_OF_TWIN = Object.fromEntries(Object.values(TWINS));

/** Those that hardly change, so a match counts without them changing. Only
 *  if nothing else matches as well, and the value has no published name. */
const STEADY = new Set(["Barometric pressure", "Outside temperature", "Supply voltage"]);

// ------------------------------------------------- the published names

const PLACE = /^mfr\.200-2([0-9A-F]{2})\.21([0-9A-F]{2})\.(\d+)-24$/;

interface Published {
  computer: string;
  /** Its published name, if one of its layouts is of this kind */
  name: string | null;
  /** Seen on a car like this one, not only published */
  seen: boolean;
}

function published(id: string, kind: string): Published | null {
  const [, computer, code, first] = PLACE.exec(id) ?? [];
  if (!computer) return null;
  // Seen at this place, on a computer like this one (see blocks.ts)
  return { computer, ...publishedOf(computer, parseInt(code, 16), Number(first) / 24 + 1, kind) };
}

/** Names a published list may use for what a standard reading is. */
const SAME: string[][] = [
  ["engine speed", "vehicle engine speed"],
  ["road speed", "vehicle speed", "speed"],
  ["barometric pressure", "air pressure"],
  ["supply voltage", "battery voltage", "voltage supply", "voltage"],
  ["throttle position", "throttle angle"],
  ["air mass", "intake air mass", "engine air mass"],
  ["intake air temperature", "intake temperature"],
  ["outside temperature", "ambient temperature"],
  ["accelerator pedal, sensor 1", "accelerator pedal", "accelerator pedal position"],
];

const plain = (name: string) => name.toLowerCase().replace(/\(.*?\)/g, "").replace(/\s+/g, " ").trim();

/** Whether a published name and a learned one say the same thing. */
function agrees(publishedName: string, learned: string) {
  const [a, b] = [plain(publishedName), plain(learned)];
  return a === b || SAME.some((group) => group.includes(a) && group.includes(b));
}

/** How a value may be named after a standard reading: not at all, only if
 *  it keeps close, or as usual. With no id, as usual. */
function allowed(id: string | undefined, twin: string): "no" | "close" | "yes" {
  const kind = KIND_OF_TWIN[twin];
  const mine = id && kind ? published(id, kind) : null;
  if (!mine) return "yes";
  if (mine.name && agrees(mine.name, twin)) return "yes";
  // A published name that was seen on such a car stands.
  if (mine.seen) return "no";
  // One that hardly changes proves little: boost pressure at idle is the
  // air pressure, and so is anything else open to the air.
  if (mine.name && STEADY.has(twin)) return "no";
  // Each wheel turns about as fast as the car goes.
  if (twin === "Road speed" && (mine.computer === "03" || /wheel/i.test(mine.name ?? ""))) return "no";
  if (twin === "Engine speed" && mine.computer !== "01") {
    // In Park the gearbox's turbine turns almost as fast as the engine.
    if (mine.computer === "02") return "no";
    return "close";
  }
  return "yes";
}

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

function fit(block: Series, twin: Twin, kindOfBoth: string, close = false): Fit {
  const gap = gapFor(kindOfBoth);
  // Close: a quarter of the usual room.
  const room = (value: number) => tolerance(kindOfBoth, block.unit, value) * (close ? 0.25 : 1);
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
    const theirs = valueAt(twin.series, at, gap, room);
    if (theirs === null) return;
    const allowed = room(theirs);
    pairs++;
    everLow = Math.min(everLow, theirs);
    everHigh = Math.max(everHigh, theirs);
    if (Math.abs(block.value[index] - theirs) > allowed) return;
    hits++;
    low = Math.min(low, theirs);
    high = Math.max(high, theirs);
    widest = Math.max(widest, allowed);
  });
  const least = room(everLow);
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

/** What a block value is, from what it and the standard readings did. Its
 *  id says what was published for it, which some names can't replace. */
export function judge(block: Series, twins: Twin[], id?: string): Verdict {
  const mine = kind(block.unit);
  if (!mine) return { state: "none" };
  const fits = twins
    .filter((twin) => kind(twin.series.unit) === mine)
    .map((twin) => [twin, allowed(id, twin.name)] as const)
    .filter(([, may]) => may !== "no")
    .map(([twin, may]) => fit(block, twin, mine, may === "close"))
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
  const all = stored()[key] ?? {};
  const learned = notOverruled(all);
  learning.set({ learned, verdicts: new Map(), last: null });
  // Kept by an older version that let a published name be replaced.
  if (Object.keys(learned).length !== Object.keys(all).length) keep();
  setLearned(nameMap(learned));
}

/** Without names a published one now stands against. */
export function notOverruled(learned: Record<string, Learned>): Record<string, Learned> {
  return Object.fromEntries(Object.entries(learned).filter(([id, one]) => allowed(id, one.name) !== "no"));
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
  for (const [id, card] of told) if (TWINS[card]) names.set(id, TWINS[card][0]);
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
    const verdict = judge(series, all, id);
    verdicts.set(id, verdict);
    const now = revise(next[id], verdict, series, all);
    if (now === next[id]) continue;
    renamed = true;
    if (now) {
      next[id] = now;
      thisSession.add(id);
    } else {
      delete next[id];
      thisSession.delete(id);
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

/** A value's learned name after this verdict: a new one, the one it had, or
 *  none once the car clearly showed otherwise, whichever session named it. */
export function revise(was: Learned | undefined, verdict: Verdict, block: Series, all: Twin[]): Learned | undefined {
  if (verdict.state === "named") return was?.name === verdict.name ? was : { name: verdict.name, twin: verdict.twin };
  if (verdict.state === "none" && was && contradicts(block, all, was.twin)) return undefined;
  return was;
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
