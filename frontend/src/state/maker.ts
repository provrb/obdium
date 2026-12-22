// Maker readings: the ones only this maker's cars have. Which car's list is in
// use, which of them the car answered, and which the user put on Live data.
//
// The requests themselves stay in the backend (backend/src/maker.rs). Here a
// reading is only an id, a name and how to show it.

import { createStore } from "../lib/store";
import { emit, listen } from "../tauri";
import { blockReading, blockReadings, isBlock, setIdents } from "./blocks";
import { vehicle } from "./connection";
import { forCar, onNamesChanged, onValues } from "./learn";
import { onScreen } from "./demand";
import { notify } from "./notifications";
import { removeCard } from "./readings";
import { goToScreen, ui } from "./ui";

export interface WhichCar {
  make: string;
  model: string;
  year: number | null;
}

export type Confidence = "learned" | "confirmed" | "other-years" | "other-model" | "related-make" | "unconfirmed";

export interface MakerReading {
  id: string;
  name: string;
  system: string;
  unit: string;
  decimals: number;
  low: number | null;
  high: number | null;
  /** Words for its values, for readings like the selected gear. */
  states: Record<string, string> | null;
  confidence: Confidence;
  technical: string;
  request: number;
}

export interface MakerValue {
  value: number;
  unit: string;
  text: string | null;
}

export interface CarReadings extends WhichCar {
  readings: MakerReading[];
  /** The readings every car shares ("car.gear") that this make can fill, and
   *  from which of `readings`, best first (backend/src/common.rs). */
  common?: Record<string, number[]>;
}

/** How many of the car's computers did what when it was checked. */
export interface Computers {
  answered: number;
  /** Replied, but only that they don't have it. */
  refused: number;
  silent: number;
}

/** How the adapter reached the engine computer. Some adapters can only ask
 *  all computers at once, and then some never answer. */
export type Reached = "alone" | "everyone" | "no";

export interface Check {
  done: number;
  total: number;
  /** How many of them come first: those for the readings every car shares. */
  first: number;
  /** Readings found so far. */
  found: number;
  started: number;
}

export const maker = createStore({
  /** Every make and model there is a list for. `null` until asked for. */
  cars: null as { make: string; models: string[] }[] | null,
  /** The list in use. `null` when no car is known, or its make has none. */
  car: null as CarReadings | null,
  /** A list was asked for and there was none. */
  none: false,
  /** Picked by hand, not read from the VIN. */
  picked: false,
  /** Ids the car answered when it was checked. `null` until then. */
  answered: null as Set<string> | null,
  computers: null as Computers | null,
  /** Null: not tested. */
  reached: null as Reached | null,
  /** Ids on Live data. */
  live: [] as string[],
  /** The last value of each, while the app is open. */
  values: new Map<string, MakerValue | null>(),
  check: null as Check | null,
  /** The last check that got to the end, for showing that it did. */
  ended: null as { at: number; check: Check } | null,
  /** What this car was asked so far, answered or not. The next check leaves
   *  out what got no answer. */
  tried: [] as string[],
  /** The only check so far was stopped before the end. */
  partial: false,
  problem: null as string | null,
});

/** What a reading every car shares is read from: the best one the car
 *  answered, or before a check the first to try. Null: it has none. */
export function commonFrom(id: string): MakerReading | null {
  const { car, answered } = maker.get();
  const found = (car?.common?.[id] ?? []).map((index) => car!.readings[index]).filter(Boolean);
  return (answered?.size ? found.find((reading) => answered.has(reading.id)) : found[0]) ?? null;
}

// ------------------------------------------------------------------ saved

// What was found out about each car, by VIN, on this computer only. Never
// part of a Space or an export.
const KEY = "obdium.makerReadings";
const KEPT = 20;

interface Saved {
  car: WhichCar;
  picked: boolean;
  answered: string[] | null;
  computers?: Computers | null;
  reached?: Reached | null;
  tried?: string[];
  partial?: boolean;
  live: string[];
  /** The units of the values in blocks it answered. */
  units?: Record<string, string>;
  /** What its computers said they are: part numbers don't change. */
  texts?: Record<string, string>;
}

interface Store {
  last: string;
  cars: Record<string, Saved>;
}

function load(): Store {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "null");
    if (saved && typeof saved.last === "string" && saved.cars && typeof saved.cars === "object") return saved;
  } catch {
    // Starts empty.
  }
  return { last: "", cars: {} };
}

const NO_VIN = "unknown";
let key = NO_VIN;

function save() {
  const { car, picked, answered, computers, reached, tried, partial, live, values } = maker.get();
  if (!car) return;
  const store = load();
  const units = Object.fromEntries(car.readings.filter((reading) => isBlock(reading.id)).map((reading) => [reading.id, reading.unit]));
  const texts = Object.fromEntries(
    car.readings.flatMap((reading) => {
      const text = reading.system === "Identification" ? values.get(reading.id)?.text : null;
      return text ? [[reading.id, text]] : [];
    }),
  );
  // Last used goes last, so the oldest is the one to drop.
  delete store.cars[key];
  const entry: Saved = { car: { make: car.make, model: car.model, year: car.year }, picked, answered: answered && [...answered], computers, reached, tried, partial, live, units, texts };
  const cars = Object.entries(store.cars).slice(1 - KEPT);
  try {
    localStorage.setItem(KEY, JSON.stringify({ last: key, cars: Object.fromEntries([...cars, [key, entry]]) }));
  } catch {
    // It can be checked again.
  }
}

// -------------------------------------------------------------- which car

/** What to restore once the backend has sent the list. */
let restoring: Saved | null = null;

function ask(car: WhichCar, picked: boolean, saved: Saved | null) {
  restoring = saved;
  maker.set({ picked });
  emit("get-maker-readings", car);
}

/** What the VIN says. The backend sends "??" for what it can't tell. */
function fromVin(): WhichCar | null {
  const details = vehicle.get().details;
  if (!details || details.make === "??") return null;
  return { make: details.make, model: details.model === "??" ? "" : details.model, year: details.year };
}

let seen = "";
vehicle.subscribe(() => {
  const details = vehicle.get().details;
  if (!details) {
    seen = "";
    return;
  }
  const car = fromVin();
  const now = JSON.stringify([details.vin, car]);
  if (now === seen) return;
  seen = now;
  key = details.vin || NO_VIN;
  forCar(key);
  const saved = load().cars[key] ?? null;
  if (saved && (saved.picked || !car)) ask(saved.car, saved.picked, saved);
  else if (car) ask(car, false, saved);
  // Another car, and no telling which. The last one's list isn't its list.
  else emit("get-maker-readings", { make: "", model: "", year: null });
});

// The last car's list, so Spaces know their readings' names before connecting.
setTimeout(() => {
  const { last, cars } = load();
  if (maker.get().car || !cars[last]) return;
  key = last;
  forCar(key);
  ask(cars[last].car, cars[last].picked, cars[last]);
}, 800);

/** A car picked by hand, or back to what the VIN says. */
export function pickCar(car: WhichCar | null) {
  stopCheck();
  const next = car ?? fromVin();
  if (next) ask(next, car !== null, null);
}

export function loadCars() {
  if (!maker.get().cars) emit("get-maker-cars");
}

listen<{ make: string; models: string[] }[]>("update-maker-cars", (cars) => maker.set({ cars }));

// Agents are told which of them this car has.
let told: Set<string> | null = null;
maker.subscribe(() => {
  const { answered } = maker.get();
  if (answered === told) return;
  told = answered;
  emit("maker-answered", [...(answered ?? [])]);
});

listen<CarReadings | null>("update-maker-readings", (listed) => {
  const saved = restoring;
  restoring = null;
  const blocks = blockReadings(Object.keys(saved?.units ?? {}), (id) => saved!.units![id]);
  const car = listed && { ...listed, readings: [...listed.readings, ...blocks] };
  const known = new Set(car?.readings.map((reading) => reading.id));
  const still = (ids: string[]) => ids.filter((id) => known.has(id));
  maker.set({
    car,
    none: car === null && (maker.get().picked || fromVin() !== null),
    answered: saved?.answered ? new Set(still(saved.answered)) : null,
    computers: saved?.computers ?? null,
    reached: saved?.reached ?? null,
    tried: saved?.tried ?? [],
    partial: saved?.partial ?? false,
    ended: null,
    live: still(saved?.live ?? []),
    values: new Map(
      Object.entries(saved?.texts ?? {})
        .filter(([id]) => known.has(id))
        .map(([id, text]) => [id, { value: 0, unit: "", text }]),
    ),
    check: null,
    problem: null,
  });
  onScreen.set({ maker: maker.get().live });
  if (car) save();
});

// --------------------------------------------------------------- checking

interface Progress {
  done: number;
  total: number;
  first?: number;
  answers: { id: string; value: MakerValue | null }[];
  finished: boolean;
  stopped: boolean;
  problem: string | null;
  computers?: Computers | null;
  reached?: Reached | null;
  common?: { id: string; value: MakerValue | null }[];
  tried?: string[];
}

let found = new Set<string>();
let everything = false;

/** Asks the car for its readings. After the first time only for those it
 *  answered and those it wasn't asked for yet, unless `all`. */
export function checkCar(all = false) {
  const { check, car, tried, reached } = maker.get();
  if (check || !car) return;
  found = new Set();
  everything = all;
  maker.set({ check: { done: 0, total: 0, first: 0, found: 0, started: Date.now() }, ended: null, problem: null });
  emit("check-maker-readings", { tried: all ? [] : tried, reached });
}

export function stopCheck() {
  if (maker.get().check) emit("stop-maker-check");
}

listen<Progress>("maker-check", ({ done, total, first = 0, answers, finished, stopped, problem, computers, reached, common, tried = [] }) => {
  const was = maker.get();
  if (!was.check) return;
  const values = new Map(maker.get().values);
  for (const { id, value } of answers) {
    found.add(id);
    values.set(id, value);
  }
  for (const { id, value } of common ?? []) values.set(id, value);
  const check = { ...was.check, done, total, first, found: found.size };
  if (!finished) {
    maker.set({ check, values });
    return;
  }
  // Only a check of everything that got to the end replaces what was known.
  const before = stopped || !everything ? [...(was.answered ?? [])] : [];
  const answered = new Set([...before, ...found]);
  const nothing = stopped && answered.size === 0;
  // Those in blocks are only known once they answered.
  const was_units = new Map(was.car?.readings.map((reading) => [reading.id, reading.unit]));
  const blocks = blockReadings(nothing ? [] : answered, (id) => values.get(id)?.unit ?? was_units.get(id) ?? "");
  const withBlocks = was.car && { ...was.car, readings: [...was.car.readings.filter((reading) => !isBlock(reading.id)), ...blocks] };
  maker.set({
    car: withBlocks,
    live: was.live.filter((id) => !isBlock(id) || answered.has(id)),
    check: null,
    ended: stopped ? null : { at: Date.now(), check },
    values,
    problem,
    answered: nothing ? was.answered : answered,
    computers: stopped ? null : (computers ?? null),
    reached: reached ?? null,
    tried: [...new Set([...(stopped || !everything ? was.tried : []), ...tried])],
    partial: stopped && (was.partial || was.answered === null) && was.tried.length + tried.length > 0,
  });
  save();
  // It can take minutes, so say so to someone who went elsewhere meanwhile.
  if (!stopped && ui.get().screen !== "maker-readings") {
    notify({
      key: "maker-check",
      kind: "done",
      text: `Your car answered ${answered.size} of ${maker.get().car?.readings.length ?? 0} manufacturer PIDs.`,
      action: { label: "View", run: () => goToScreen("maker-readings") },
    });
  }
});

// The connection going away takes the check with it.
vehicle.subscribe(() => {
  if (!vehicle.get().details && maker.get().check) maker.set({ check: null });
});

listen<{ source?: string; value: number; unit: string; text?: string }>("update-card", ({ source, value, unit, text }) => {
  const common = source !== undefined && maker.get().car?.common?.[source] !== undefined;
  if (!source || !(common || (source.startsWith("mfr.") && maker.get().values.has(source)))) return;
  const values = new Map(maker.get().values);
  values.set(source, unit.toUpperCase() === "NO DATA" ? null : { value, unit, text: text ?? null });
  maker.set({ values });
});

/** Names block readings again, after names were learned or forgotten. */
function renameBlocks() {
  const { car } = maker.get();
  if (!car) return;
  const readings = car.readings.map((reading) => (isBlock(reading.id) ? (blockReading(reading.id, reading.unit) ?? reading) : reading));
  maker.set({ car: { ...car, readings } });
}
onNamesChanged(renameBlocks);
// Which published names hold depends on which computers the car has, so
// they are named again once one says what it is.
let seenValues: Map<string, MakerValue | null> | null = null;
let seenTexts = "";
maker.subscribe(() => {
  const { values } = maker.get();
  if (values === seenValues) return;
  seenValues = values;
  const texts: Record<string, string> = {};
  for (const [id, value] of values) if (value?.text && isBlock(id)) texts[id] = value.text;
  const key = JSON.stringify(texts);
  if (key === seenTexts) return;
  seenTexts = key;
  setIdents(texts);
  renameBlocks();
});
// While learning, the rows show what is being read.
onValues((latest) => {
  const values = new Map(maker.get().values);
  for (const [id, { value, unit }] of latest) values.set(id, { value, unit, text: null });
  maker.set({ values });
});

// --------------------------------------------------------------- Live data

/** Puts a reading on Live data and Graphs, or takes it off. */
export function toggleLive(reading: MakerReading) {
  const { live } = maker.get();
  const on = !live.includes(reading.id);
  maker.set({ live: on ? [...live, reading.id] : live.filter((id) => id !== reading.id) });
  onScreen.set({ maker: maker.get().live });
  save();
  if (!on) {
    // One that was already on its way can put the card back.
    removeCard(reading.name);
    setTimeout(() => removeCard(reading.name), 2000);
  }
}

/** Forgets what was found out about a car. */
export function forgetCarReadings(vin: string) {
  const { last, cars } = load();
  delete cars[vin];
  try {
    localStorage.setItem(KEY, JSON.stringify({ last: last === vin ? "" : last, cars }));
  } catch {
    // Nothing was kept, then.
  }
}
