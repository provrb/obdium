// Maker readings: the ones only this maker's cars have. Which car's list is in
// use, which of them the car answered, and which the user put on Live data.
//
// The requests themselves stay in the backend (backend/src/maker.rs). Here a
// reading is only an id, a name and how to show it.

import { createStore } from "../lib/store";
import { emit, listen } from "../tauri";
import { vehicle } from "./connection";
import { onScreen } from "./demand";
import { notify } from "./notifications";
import { removeCard } from "./readings";
import { goToScreen, ui } from "./ui";

export interface WhichCar {
  make: string;
  model: string;
  year: number | null;
}

export type Confidence = "confirmed" | "other-years" | "other-model" | "related-make" | "unconfirmed";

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
}

/** How many of the car's computers did what when it was checked. */
export interface Computers {
  answered: number;
  /** Replied, but only that they don't have it. */
  refused: number;
  silent: number;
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
  /** Ids on Live data. */
  live: [] as string[],
  /** The last value of each, while the app is open. */
  values: new Map<string, MakerValue | null>(),
  check: null as { done: number; total: number } | null,
  problem: null as string | null,
});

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
  live: string[];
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
  const { car, picked, answered, computers, live } = maker.get();
  if (!car) return;
  const store = load();
  // Last used goes last, so the oldest is the one to drop.
  delete store.cars[key];
  const entry: Saved = { car: { make: car.make, model: car.model, year: car.year }, picked, answered: answered && [...answered], computers, live };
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

listen<CarReadings | null>("update-maker-readings", (car) => {
  const saved = restoring;
  restoring = null;
  const known = new Set(car?.readings.map((reading) => reading.id));
  const still = (ids: string[]) => ids.filter((id) => known.has(id));
  maker.set({
    car,
    none: car === null && (maker.get().picked || fromVin() !== null),
    answered: saved?.answered ? new Set(still(saved.answered)) : null,
    computers: saved?.computers ?? null,
    live: still(saved?.live ?? []),
    values: new Map(),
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
  answers: { id: string; value: MakerValue | null }[];
  finished: boolean;
  stopped: boolean;
  problem: string | null;
  computers?: Computers | null;
}

let found = new Set<string>();

export function checkCar() {
  if (maker.get().check || !maker.get().car) return;
  found = new Set();
  maker.set({ check: { done: 0, total: 0 }, problem: null });
  emit("check-maker-readings");
}

export function stopCheck() {
  if (maker.get().check) emit("stop-maker-check");
}

listen<Progress>("maker-check", ({ done, total, answers, finished, stopped, problem, computers }) => {
  if (!maker.get().check) return;
  const values = new Map(maker.get().values);
  for (const { id, value } of answers) {
    found.add(id);
    values.set(id, value);
  }
  if (!finished) {
    maker.set({ check: { done, total }, values });
    return;
  }
  // A check that ended early only adds to what was known before.
  const before = stopped ? [...(maker.get().answered ?? [])] : [];
  const answered = new Set([...before, ...found]);
  const nothing = stopped && answered.size === 0;
  maker.set({ check: null, values, problem, answered: nothing ? maker.get().answered : answered, computers: stopped ? null : (computers ?? null) });
  save();
  // It can take minutes, so say so to someone who went elsewhere meanwhile.
  if (!stopped && ui.get().screen !== "maker-readings") {
    notify({
      key: "maker-check",
      kind: "done",
      text: `Your car answered ${answered.size} of ${maker.get().car?.readings.length ?? 0} maker readings.`,
      action: { label: "View", run: () => goToScreen("maker-readings") },
    });
  }
});

// The connection going away takes the check with it.
vehicle.subscribe(() => {
  if (!vehicle.get().details && maker.get().check) maker.set({ check: null });
});

listen<{ source?: string; value: number; unit: string; text?: string }>("update-card", ({ source, value, unit, text }) => {
  if (!source?.startsWith("mfr.") || !maker.get().values.has(source)) return;
  const values = new Map(maker.get().values);
  values.set(source, unit.toUpperCase() === "NO DATA" ? null : { value, unit, text: text ?? null });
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
