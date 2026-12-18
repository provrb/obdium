// Desktop and preview share timestamped update-card readings outside React.
// Each widget subscribes to its source IDs.
// - a missing value is a gap (null), never 0;
// - every source has a state that says why it has no value;
// - subscribers hear about changes at most once per animation frame.

import { useSyncExternalStore } from "react";
import { createStore } from "../../src/lib/store";
import { connection } from "../../src/state/connection";
import { listen } from "../../src/tauri";
import { sourceForLegacy, sourceInfo, type SourceInfo } from "./sources";
import { written } from "./units";

export interface Sample {
  /** Milliseconds, performance.now() clock. */
  t: number;
  /** Null: the vehicle answered NO DATA, or the link dropped. A gap. */
  v: number | null;
}

/** Ten minutes at the fastest rate a reading is asked for (4 a second). */
const CAPACITY = 2400;

interface Series {
  samples: Sample[];
  /** The unit as the backend last sent it (it applies unit preferences). */
  unit: string | null;
  version: number;
}

const series = new Map<string, Series>();
const listeners = new Set<() => void>();
let frame = 0;
/** Bumped by the clock, so ages ("4 s old") and graph windows move. */
let clock = 0;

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

listen<{ name: string; value: number; unit: string }>("update-card", (payload) => {
  const source = sourceForLegacy(payload.name ?? "");
  if (!source || !connection.get().connected || (source.requires === "vehicle" && connection.get().vehicleQuiet)) return;
  const noData = !Number.isFinite(payload.value) || (payload.unit ?? "").trim().toUpperCase() === "NO DATA";
  push(source.id, noData ? null : payload.value, noData ? undefined : written(payload.unit ?? ""));
});

// When the link drops, every series gets a gap, so no line is drawn across
// the time the app wasn't reading.
let wasConnected = connection.get().connected;
let wasQuiet = connection.get().vehicleQuiet;
connection.subscribe(() => {
  const { connected, vehicleQuiet } = connection.get();
  if (!wasConnected && connected) {
    series.clear();
    unsupported.set({ ids: new Set() });
    running = null;
  }
  if (wasConnected && (!connected || vehicleQuiet !== wasQuiet)) {
    for (const id of series.keys()) {
      if (!connected || sourceInfo(id)?.requires === "vehicle") push(id, null);
    }
  }
  wasQuiet = vehicleQuiet;
  clock++;
  wasConnected = connected;
  notifySoon();
});

setInterval(() => {
  clock++;
  listeners.forEach((listener) => listener());
}, 500);

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const samplesOf = (id: string): readonly Sample[] => series.get(id)?.samples ?? [];
export const unitOf = (id: string) => series.get(id)?.unit ?? sourceInfo(id)?.unit ?? "";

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
  | { kind: "unsupported"; why: string }
  | { kind: "needs-vehicle" }
  | { kind: "disconnected" };

export function stateOf(id: string): SourceState {
  const source = sourceInfo(id);
  const link = connection.get();
  if (!source) return { kind: "unsupported", why: id.startsWith("mfr.") ? "This car has no such maker reading" : "Unknown reading" };
  if (link.connected && unsupported.get().ids.has(id)) return { kind: "unsupported", why: "This vehicle doesn't report it" };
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
    case "unsupported":
      return { title: "Not supported", detail: state.why + "." };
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
  if (!link.connected) return "Not connected";
  if (link.demo) return "Demo mode";
  return link.vehicleQuiet ? "Adapter only" : "Connected";
}

export type { SourceInfo };
