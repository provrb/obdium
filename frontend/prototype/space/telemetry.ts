// Desktop and preview share timestamped update-card readings outside React.
// Each widget subscribes to its source IDs.
// - a missing value is a gap (null), never 0;
// - every source has a state that says why it has no value;
// - subscribers hear about changes at most once per animation frame.
//
// Everything is read as of one moment, `now()`. Normally that is the present.
// Looking back over the last ten minutes, or playing a recording, moves it,
// and every widget and graph follows.

import { useSyncExternalStore } from "react";
import { createStore } from "../../src/lib/store";
import { connection } from "../../src/state/connection";
import { listen } from "../../src/tauri";
import { makerSources, notFromMaker, setRecordedSources, sourceForLegacy, sourceInfo, type SourceInfo } from "./sources";
import { written } from "./units";

export interface Sample {
  /** Milliseconds, performance.now() clock. */
  t: number;
  /** Null: the vehicle answered NO DATA, or the link dropped. A gap. */
  v: number | null;
  /** Only in a recording made while the unit was changed in Preferences. */
  u?: string;
}

/** How far back the app remembers while it reads. */
export const HISTORY_MS = 600_000;

/** Ten minutes at the fastest rate a reading is asked for (4 a second). */
const CAPACITY = 2400;

interface Series {
  samples: Sample[];
  /** The unit as the backend last sent it (it applies unit preferences). */
  unit: string | null;
  version: number;
  /** A recording whose unit changed partway: samples carry their own. */
  mixed?: boolean;
  /** See intervalOf. */
  spacing?: { version: number; ms: number };
}

const series = new Map<string, Series>();
const listeners = new Set<() => void>();
let frame = 0;
/** Bumped by the clock, so ages ("4 s old") and graph windows move. */
let clock = 0;

/** The moment being looked at: null is the present. */
export const view = createStore({ at: null as number | null });
/** How long the open recording is. Null: not playing one. */
let recorded: number | null = null;

export const now = () => view.get().at ?? performance.now();
export const isRecorded = () => recorded !== null;

function seriesFor(id: string): Series {
  let entry = series.get(id);
  if (!entry) series.set(id, (entry = { samples: [], unit: null, version: 0 }));
  return entry;
}

function notifySoon() {
  if (frame) return;
  frame = requestAnimationFrame(() => {
    frame = 0;
    listeners.forEach((listener) => listener());
  });
}

function push(id: string, v: number | null, unit?: string) {
  const entry = seriesFor(id);
  if (unit && entry.unit && unit !== entry.unit && v !== null) entry.samples.length = 0;
  entry.samples.push({ t: performance.now(), v });
  if (entry.samples.length > CAPACITY) entry.samples.splice(0, entry.samples.length - CAPACITY);
  if (unit !== undefined && v !== null) entry.unit = unit;
  entry.version++;
  notifySoon();
}

// A successful Mode 01 survey can rule out bindings. An empty response
// is inconclusive, and must not suppress all readings on a quiet bus.
export const unsupported = createStore({ ids: new Set<string>() });
listen<{ mode: string; pid: string; supported: boolean }[] | null>("update-pids", rows => {
  if (!rows?.some(r => r.supported) || !connection.get().connected) return;
  const ids = new Set(rows.filter(r => r.mode === "01" && !r.supported).map(r => "obd.01." + r.pid.toUpperCase()));
  unsupported.set({ ids });
  clock++;
  notifySoon();
});

/** Why this car can't give a reading, as far as is known. Null: it may. A
 *  standard one the car lacks can still come from its maker's. */
export function lacking(id: string): string | null {
  if (id.startsWith("car.")) return connection.get().demo ? "The demo recording has no manufacturer PIDs" : notFromMaker(id);
  return unsupported.get().ids.has(id) && (connection.get().demo || notFromMaker(id) !== null) ? "This vehicle doesn't report it" : null;
}

// Another car's list, or what a check found, can change what a widget shows.
makerSources.subscribe(() => {
  clock++;
  notifySoon();
});

listen<{ name: string; value: number; unit: string }>("update-card", (payload) => {
  if (recorded !== null || !connection.get().connected) return;
  const source = sourceForLegacy(payload.name ?? "");
  if ((!source || source.requires === "vehicle") && connection.get().vehicleQuiet) return;
  const noData = !Number.isFinite(payload.value) || (payload.unit ?? "").trim().toUpperCase() === "NO DATA";
  push(seriesKey(payload.name ?? ""), noData ? null : payload.value, noData ? undefined : written(payload.unit ?? ""));
});

/** Where a reading's history is kept. Your own PIDs have no source, but the
 *  Graphs screen can still draw them. */
export const seriesKey = (name: string) => sourceForLegacy(name)?.id ?? `name:${name.trim().toUpperCase()}`;

// When the link drops, every series gets a gap, so no line is drawn across
// the time the app wasn't reading.
let wasConnected = connection.get().connected;
let wasQuiet = connection.get().vehicleQuiet;
connection.subscribe(() => {
  const { connected, vehicleQuiet } = connection.get();
  if (!wasConnected && connected) {
    series.clear();
    recorded = null;
    if (view.get().at !== null) view.set({ at: null });
    unsupported.set({ ids: new Set() });
    running = null;
  }
  if (recorded === null && wasConnected && (!connected || vehicleQuiet !== wasQuiet)) {
    for (const id of series.keys()) {
      if (!connected || sourceInfo(id)?.requires !== "adapter") push(id, null);
    }
  }
  wasQuiet = vehicleQuiet;
  clock++;
  wasConnected = connected;
  notifySoon();
});

/** The oldest moment there is something from. Null: nothing was read yet. */
export function historyStart(): number | null {
  if (recorded !== null) return 0;
  let first = Infinity;
  for (const { samples } of series.values()) if (samples.length) first = Math.min(first, samples[0].t);
  return isFinite(first) ? Math.max(first, performance.now() - HISTORY_MS) : null;
}

/** The newest moment: the end of the recording, or the present. */
export const historyEnd = () => recorded ?? performance.now();

/** Looks at an earlier moment. Null, or close to the present, is live again. */
export function lookAt(t: number | null) {
  const start = historyStart();
  let at = t;
  if (recorded !== null) at = Math.min(recorded, Math.max(0, t ?? 0));
  else if (at === null || start === null || at > performance.now() - 750) at = null;
  else at = Math.max(start, at);
  if (at === view.get().at) return;
  running = null;
  view.set({ at });
  clock++;
  notifySoon();
}

export interface RecordedSeries {
  id: string;
  name: string;
  samples: Sample[];
  unit: string;
  mixed: boolean;
  /** Words for values, for readings like the selected gear. */
  states?: Record<string, string>;
}

/** Puts a recording in place of what was read live, at its first moment. */
export function openRecorded(all: RecordedSeries[], length: number) {
  series.clear();
  unsupported.set({ ids: new Set() });
  // Maker readings of a car that isn't this one still need a name.
  setRecordedSources(all);
  for (const { id, samples, unit, mixed } of all) series.set(id, { samples, unit, mixed, version: 1 });
  recorded = length;
  running = null;
  view.set({ at: 0 });
  clock++;
  notifySoon();
}

export function closeRecorded() {
  if (recorded === null) return;
  recorded = null;
  series.clear();
  running = null;
  view.set({ at: null });
  clock++;
  notifySoon();
}

setInterval(() => {
  clock++;
  // What is looked at stays put until it's more than ten minutes ago.
  const { at } = view.get();
  if (at !== null && recorded === null) lookAt(at);
  listeners.forEach((listener) => listener());
}, 500);

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** How many samples there are up to `t`. They are in order. */
function upTo(samples: readonly Sample[], t: number) {
  let low = 0;
  let high = samples.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (samples[middle].t <= t) low = middle + 1;
    else high = middle;
  }
  return low;
}

const cut = new WeakMap<Series, { count: number; version: number; samples: readonly Sample[] }>();

/** A reading's history up to the moment being looked at, oldest first. */
export function samplesOf(id: string): readonly Sample[] {
  const entry = series.get(id);
  if (!entry) return [];
  const { at } = view.get();
  if (at === null) return entry.samples;
  const count = upTo(entry.samples, at);
  const last = cut.get(entry);
  if (last?.count === count && last.version === entry.version) return last.samples;
  let samples: readonly Sample[] = entry.samples.slice(0, count);
  if (entry.mixed && count) {
    // One line can't be in two units: only since the last change.
    const unit = samples.findLast((s) => s.v !== null)?.u;
    const change = samples.findLastIndex((s) => s.v !== null && s.u !== unit);
    samples = samples.slice(change + 1);
  }
  cut.set(entry, { count, version: entry.version, samples });
  return samples;
}

/** Longer than this between two samples is a break, not a slow reading. */
const BREAK_MS = 40_000;

/** How often a reading comes in: as its source says or, when it was read less
 *  often than that (a slow adapter, or only for a recording), as its history
 *  shows. One gap in ten may be longer, so a page that was closed for a while
 *  doesn't count. */
export function intervalOf(id: string): number {
  const named = sourceInfo(id)?.interval ?? 1000;
  const entry = series.get(id);
  if (!entry) return named;
  if (entry.spacing?.version !== entry.version) {
    const gaps: number[] = [];
    for (let i = 1; i < entry.samples.length; i++) {
      const gap = entry.samples[i].t - entry.samples[i - 1].t;
      if (gap <= BREAK_MS) gaps.push(gap);
    }
    gaps.sort((a, b) => a - b);
    const ms = gaps.length > 1 ? gaps[Math.floor((gaps.length - 1) * 0.9)] : 0;
    entry.spacing = { version: entry.version, ms };
  }
  return Math.max(named, entry.spacing.ms);
}

/** The longest time between two samples that a line is drawn across. */
export const longestGap = (id: string) => Math.max(3000, intervalOf(id) * 2.5);

/** Looking back, a value older than this says nothing about that moment. */
export const tooOld = (id: string) => Math.max(15_000, intervalOf(id) * 4);

export function unitOf(id: string): string {
  const entry = series.get(id);
  return (entry?.mixed && samplesOf(id).findLast((s) => s.v !== null)?.u) || entry?.unit || sourceInfo(id)?.unit || "";
}

/** Re-renders when any of these sources changes, or the clock ticks. */
export function useTelemetry(ids: readonly string[]) {
  const key = ids.join("|");
  return useSyncExternalStore(subscribe, () => `${clock}:${key}:${ids.map((id) => series.get(id)?.version ?? 0).join(",")}`);
}

// ------------------------------------------------------------------ states

export type SourceState =
  | { kind: "live" }
  | { kind: "stale"; age: number }
  | { kind: "waiting" }
  | { kind: "no-data" }
  /** Looking back at a time nobody asked the car for it. */
  | { kind: "not-read" }
  | { kind: "unsupported"; why: string }
  | { kind: "needs-vehicle" }
  | { kind: "disconnected" };

function pastStateOf(id: string, source: SourceInfo): SourceState {
  if (source.provenance === "derived") return stateOf("obd.01.0C");
  if (source.kind === "status") return { kind: "live" };
  if (recorded !== null && !series.has(id)) return { kind: "unsupported", why: "It isn't in this recording" };
  const samples = samplesOf(id);
  const last = samples[samples.length - 1];
  if (!last) return { kind: "not-read" };
  const age = now() - last.t;
  if (age > tooOld(id)) return { kind: "not-read" };
  if (last.v === null) return { kind: "no-data" };
  return age > longestGap(id) ? { kind: "stale", age } : { kind: "live" };
}

export function stateOf(id: string): SourceState {
  const source = sourceInfo(id);
  const link = connection.get();
  if (source && view.get().at !== null) return pastStateOf(id, source);
  if (!source) return { kind: "unsupported", why: id.startsWith("mfr.") ? "This car has no such manufacturer PID" : "Unknown reading" };
  const why = link.connected && !(link.vehicleQuiet && id.startsWith("car.")) ? lacking(id) : null;
  if (why) return { kind: "unsupported", why };
  if (!link.connected) return { kind: "disconnected" };
  if (link.demo && source.requires === "adapter" && source.kind === "number")
    return { kind: "unsupported", why: "The demo recording has no adapter readings" };
  if (source.requires === "vehicle" && link.vehicleQuiet) return { kind: "needs-vehicle" };

  if (source.provenance === "derived") return stateOf("obd.01.0C");
  if (source.kind === "status") return { kind: "live" };

  const samples = samplesOf(id);
  const last = samples[samples.length - 1];
  if (!last) return { kind: "waiting" };
  if (last.v === null) return { kind: "no-data" };
  const age = performance.now() - last.t;
  if (age > Math.max(3000, source.interval * 2.5)) return { kind: "stale", age };
  return { kind: "live" };
}

/** The latest value, or null when there isn't one to show. */
export function latest(id: string): number | null {
  const samples = samplesOf(id);
  return samples[samples.length - 1]?.v ?? null;
}

/** The value at the moment being looked back at, or null when nobody asked the
 *  car for it around then. */
export function valueThen(id: string): number | null {
  const last = samplesOf(id).at(-1);
  return last && now() - last.t <= tooOld(id) ? last.v : null;
}

/** The first candidate this vehicle can give: bindings are ordered, so a
 *  shared Space can ask for boost pressure and fall back to manifold
 *  pressure on a car without it. */
export function resolve(candidates: readonly string[]): { id: string; fallback: boolean } | null {
  if (candidates.length === 0) return null;
  const index = candidates.findIndex((id) => stateOf(id).kind !== "unsupported");
  return index === -1 ? { id: candidates[0], fallback: false } : { id: candidates[index], fallback: index > 0 };
}

export function describeState(state: SourceState): { label: string; tone: "good" | "warn" | "bad" | "quiet" } {
  switch (state.kind) {
    case "live":
      return { label: "Live", tone: "good" };
    case "stale":
      return { label: `${(state.age / 1000).toFixed(1)} s old`, tone: "warn" };
    case "waiting":
      return { label: "Waiting", tone: "quiet" };
    case "no-data":
      return { label: "No data", tone: "quiet" };
    case "not-read":
      return { label: "Not read", tone: "quiet" };
    case "unsupported":
      return { label: "Not supported", tone: "quiet" };
    case "needs-vehicle":
      return { label: "Needs the vehicle", tone: "quiet" };
    case "disconnected":
      return { label: "Not connected", tone: "quiet" };
  }
}

/** Why there is no value, in a sentence, for the widget body. */
export function explainState(state: SourceState): { title: string; detail: string } | null {
  switch (state.kind) {
    case "waiting":
      return { title: "Waiting", detail: "Requested, no reply yet." };
    case "no-data":
      return { title: "No data", detail: "No valid reading was returned." };
    case "not-read":
      return { title: "Not read", detail: "OBDium wasn't reading this at that time." };
    case "unsupported":
      return { title: recorded !== null ? "Not recorded" : "Not supported", detail: state.why + "." };
    case "needs-vehicle":
      return { title: "Needs the vehicle", detail: "The adapter is connected but the car isn't answering. Is the ignition on?" };
    case "disconnected":
      return { title: "Not connected", detail: "Connect an adapter to read this." };
    default:
      return null;
  }
}

// ----------------------------------------------------------- derived values

/** Engine running, from engine speed with hysteresis so idle wobble near
 *  the threshold doesn't flicker. Null when speed is unknown. */
let running: boolean | null = null;
export function engineRunning(): boolean | null {
  const state = stateOf("obd.01.0C");
  const rpm = latest("obd.01.0C");
  if ((state.kind !== "live" && state.kind !== "stale") || rpm === null) return (running = null);
  if (running === null) running = rpm > 400;
  else if (running && rpm < 250) running = false;
  else if (!running && rpm > 400) running = true;
  return running;
}

export function connectionText(): string {
  const link = connection.get();
  if (recorded !== null) return "Playing a recording";
  if (!link.connected) return "Not connected";
  if (link.demo) return "Demo mode";
  return link.vehicleQuiet ? "Adapter only" : "Connected";
}

export type { SourceInfo };
