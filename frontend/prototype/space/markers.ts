// Moments marked while reading or playing a recording, by pressing M or by an
// alert. Graphs and the timeline show them.

import { createStore } from "../../src/lib/store";
import { connection } from "../../src/state/connection";
import { isRecorded, now, view } from "./telemetry";

export interface Marker {
  id: string;
  /** On the same clock as the readings: see now() in telemetry.ts. */
  t: number;
  note: string;
}

const MOST = 500;

export const markers = createStore({
  /** In order of time. */
  list: [] as Marker[],
  /** The one whose note is being typed. */
  naming: null as string | null,
});

/** Something is being read, or was and is being looked at. */
export const canMark = () => isRecorded() || connection.get().connected || view.get().at !== null;

export function mark(note = "", t = now()): Marker | null {
  if (!canMark()) return null;
  const marker = { id: crypto.randomUUID(), t, note };
  const list = [...markers.get().list, marker].sort((a, b) => a.t - b.t);
  markers.set({ list: list.slice(-MOST) });
  return marker;
}

export function setNote(id: string, note: string) {
  markers.set(({ list }) => ({ list: list.map((marker) => (marker.id === id ? { ...marker, note: note.trim().slice(0, 200) } : marker)) }));
}

export function removeMarker(id: string) {
  markers.set(({ list }) => ({ list: list.filter((marker) => marker.id !== id) }));
}

// Another connection starts a new history.
let wasConnected = connection.get().connected;
connection.subscribe(() => {
  const { connected } = connection.get();
  if (connected && !wasConnected) markers.set({ list: [], naming: null });
  wasConnected = connected;
});

/** 3:07, or 1:03:07 from an hour on. */
export function duration(ms: number) {
  const total = Math.max(0, Math.floor(ms / 1000));
  const [h, m, s] = [Math.floor(total / 3600), Math.floor(total / 60) % 60, total % 60];
  return (h ? `${h}:${String(m).padStart(2, "0")}` : String(m)) + `:${String(s).padStart(2, "0")}`;
}

/** A moment as people say it: the time of day, or how far into a recording. */
export const momentText = (t: number) =>
  isRecorded() ? duration(t) : new Date(Date.now() - performance.now() + t).toLocaleTimeString([], { hour: "numeric", minute: "2-digit", second: "2-digit" });

