// Recording what OBDium reads, and playing it back. The backend writes the
// file as the readings come in (backend/src/recordings.rs). To play one, its
// readings take the place of the live ones in telemetry.ts and a timer moves
// the moment being looked at.

import { createStore } from "../../src/lib/store";
import { connection, disconnectElm, vehicle } from "../../src/state/connection";
import { onScreen } from "../../src/state/demand";
import { notify } from "../../src/state/notifications";
import { resetReadings, showReading } from "../../src/state/readings";
import { goToScreen } from "../../src/state/ui";
import { invoke, listen } from "../../src/tauri";
import { markers, type Marker } from "./markers";
import { closeRecorded, isRecorded, lookAt, openRecorded, seriesKey, tooOld, view, type RecordedSeries, type Sample } from "./telemetry";
import { written } from "./units";

export interface Recording {
  id: string;
  name: string;
  startedAt: string;
  car: { make: string; model: string; year: number | null } | null;
  carId: string | null;
  /** Made from example data, not a car. */
  example: boolean;
  lengthMs: number;
  readings: number;
  markers: Marker[];
}

interface Loaded {
  recording: Recording;
  series: { source: string; name: string; t: number[]; v: (number | null)[]; units: [from: number, unit: string][]; words: Record<string, string> }[];
}

export const recordings = createStore({
  /** Null until they've been listed. */
  list: null as Recording[] | null,
  problem: null as string | null,
});

export const recorder = createStore({
  active: null as { recording: Recording; started: number } | null,
  busy: false,
});

export const player = createStore({
  open: null as Recording | null,
  playing: false,
  speed: 1,
  /** The one being opened. */
  opening: null as string | null,
});

const problem = (key: string, text: string) => (error: unknown) => {
  notify({ key, kind: "problem", text, why: typeof error === "string" ? error : undefined });
};

// ------------------------------------------------------------------- list

export async function loadRecordings() {
  try {
    recordings.set({ list: await invoke<Recording[]>("recordings_list"), problem: null });
  } catch (error) {
    recordings.set({ problem: String(error) });
  }
}

const replace = (changed: Recording) =>
  recordings.set(({ list }) => ({ list: list?.map((one) => (one.id === changed.id ? changed : one)) ?? null }));

export async function renameRecording(id: string, name: string) {
  try {
    replace(await invoke<Recording>("recording_rename", { id, name }));
    const { open } = player.get();
    if (open?.id === id) player.set({ open: { ...open, name: name.trim() } });
  } catch (error) {
    problem("recordings", "Couldn't rename the recording.")(error);
  }
}

export async function deleteRecording(id: string) {
  if (player.get().open?.id === id) closePlayer();
  try {
    await invoke("recording_delete", { id });
    recordings.set(({ list }) => ({ list: list?.filter((one) => one.id !== id) ?? null }));
  } catch (error) {
    problem("recordings", "Couldn't delete the recording.")(error);
  }
}

// -------------------------------------------------------------- recording

/** The window's id for the car in use, set by cars.ts. */
let carId: string | null = null;
export const setRecordingCar = (id: string | null) => void (carId = id);

const known = (text: string) => (text === "??" ? "" : text);

export async function startRecording() {
  if (recorder.get().active || recorder.get().busy || !connection.get().connected) return;
  recorder.set({ busy: true });
  const details = vehicle.get().details;
  try {
    const recording = await invoke<Recording>("recording_start", {
      car: details && { make: known(details.make), model: known(details.model), year: details.year },
      carId,
    });
    recorder.set({ active: { recording, started: performance.now() } });
    keepReading();
  } catch (error) {
    problem("recording", "Couldn't start recording.")(error);
  }
  recorder.set({ busy: false });
}

function saved(recording: Recording | null, text = "Recording saved.", why?: string) {
  recorder.set({ active: null });
  onScreen.set({ recording: null });
  void loadRecordings();
  if (!recording) {
    notify({ key: "recording", kind: "problem", text: "Recording stopped.", why: "What was recorded so far may still be in your recordings." });
    return;
  }
  notify({
    key: "recording",
    kind: why ? "problem" : "done",
    text,
    why,
    action: { label: "View", run: () => goToScreen("recordings") },
  });
}

export async function stopRecording() {
  if (!recorder.get().active || recorder.get().busy) return;
  recorder.set({ busy: true });
  try {
    const recording = await invoke<Recording | null>("recording_stop");
    // Null: it had just ended by itself, and recording-ended said so.
    if (recording) saved(recording);
  } catch {
    saved(null);
  }
  recorder.set({ busy: false });
}

listen<{ recording: Recording | null; why: "disconnected" | "full" | "failed" }>("recording-ended", ({ recording, why }) => {
  if (why === "disconnected") saved(recording);
  else if (why === "full") saved(recording, "Recording stopped.", "It reached the longest a recording can be. Everything up to now is saved.");
  else saved(recording, "Recording stopped.", "Couldn't write to the disk. Check that it isn't full.");
});

// A recording keeps every reading. Those of the Spaces and graphs opened since
// it started are read as often as on screen, the others as there is time.
function keepReading() {
  if (!recorder.get().active) return;
  const { space, graphs, recording } = onScreen.get();
  const all = [...new Set([...(recording ?? []), ...space, ...graphs])];
  if (all.length !== recording?.length) onScreen.set({ recording: all });
}
onScreen.subscribe(keepReading);

// The markers of the recording being made or played are saved as they change.
let savedMarkers = markers.get().list;
markers.subscribe(() => {
  const { list } = markers.get();
  if (list === savedMarkers) return;
  savedMarkers = list;
  const { open } = player.get();
  const { active } = recorder.get();
  // Not when a car connecting has just cleared them.
  if (open && isRecorded()) {
    const rounded = list.map((marker) => ({ ...marker, t: Math.round(marker.t) }));
    replace({ ...open, markers: rounded });
    invoke("recording_set_markers", { id: open.id, markers: rounded }).catch(problem("markers", "Couldn't save the marker."));
  } else if (active) {
    // Not those from before the recording started.
    const inside = list.filter((marker) => marker.t >= active.started).map((marker) => ({ ...marker, t: Math.round(marker.t - active.started) }));
    invoke("recording_set_markers", { id: active.recording.id, markers: inside }).catch(problem("markers", "Couldn't save the marker."));
  }
});

// --------------------------------------------------------------- playback

interface Track {
  key: string;
  series: Loaded["series"][number];
  samples: Sample[];
  /** The last sample given to Live data. */
  shown: number;
  /** It was too old by then, so Live data has no value. */
  gone: boolean;
}

let tracks: Track[] = [];

export function readTracks(series: Loaded["series"]): { tracks: Track[]; recorded: RecordedSeries[] } {
  const found = series.map((one): Track & { recorded: RecordedSeries } => {
    const key = one.source.startsWith("mfr.") ? one.source : seriesKey(one.name);
    const units = one.units.map(([from, unit]) => [from, written(unit)] as const);
    const mixed = new Set(units.map(([, unit]) => unit)).size > 1;
    let at = -1;
    const samples = one.t.map((t, i): Sample => {
      while (units[at + 1]?.[0] <= i) at++;
      return mixed ? { t, v: one.v[i], u: units[at]?.[1] } : { t, v: one.v[i] };
    });
    const states = Object.keys(one.words).length ? one.words : undefined;
    return { key, series: one, samples, shown: -1, gone: false, recorded: { id: key, name: one.name, samples, unit: units[units.length - 1]?.[1] ?? "", mixed, states } };
  });
  return { tracks: found, recorded: found.map((one) => one.recorded) };
}

/** Live data and Graphs show the last value before this moment, unless it is
 *  from long before. */
function feed() {
  const { at } = view.get();
  if (!player.get().open || at === null) return;
  const next = tracks.map(({ samples, shown }) => {
    let i = shown;
    if (i >= 0 && samples[i].t > at) i = -1;
    while (i + 1 < samples.length && samples[i + 1].t <= at) i++;
    return i;
  });
  // Back to before a reading's first value: it isn't known yet.
  if (next.some((i, n) => i < 0 && tracks[n].shown >= 0)) {
    resetReadings();
    for (const track of tracks) track.shown = -1;
  }
  tracks.forEach((track, n) => {
    const gone = next[n] >= 0 && at - track.samples[next[n]].t > tooOld(track.key);
    if (next[n] === track.shown && gone === track.gone) return;
    track.shown = next[n];
    track.gone = gone;
    const { source, name, units, v, words } = track.series;
    const value = gone ? null : v[track.shown];
    const unit = units.findLast(([from]) => from <= track.shown)?.[1] ?? "";
    showReading(value === null ? { source, name, value: 0, unit: "NO DATA" } : { source, name, value, unit, text: words[String(value)] });
  });
}

let fedAt = 0;
view.subscribe(() => {
  if (!player.get().open) return;
  // As often as a fast adapter would.
  const t = performance.now();
  if (player.get().playing && t - fedAt < 250) return;
  fedAt = t;
  feed();
});

let timer: ReturnType<typeof setInterval> | null = null;
let ticked = 0;

function tick() {
  const { open, speed } = player.get();
  const t = performance.now();
  const at = (view.get().at ?? 0) + (t - ticked) * speed;
  ticked = t;
  if (!open) return pause();
  lookAt(at);
  if (at >= open.lengthMs) pause();
}

export function play() {
  const { open, playing } = player.get();
  if (!open || playing) return;
  if ((view.get().at ?? 0) >= open.lengthMs) lookAt(0);
  ticked = performance.now();
  timer = setInterval(tick, 100);
  player.set({ playing: true });
}

export function pause() {
  if (timer !== null) clearInterval(timer);
  timer = null;
  if (player.get().playing) player.set({ playing: false });
  feed();
}

/** Waits for the adapter to be let go. Not for ever: it can be mid-request. */
function disconnected() {
  if (!connection.get().connected) return Promise.resolve(true);
  return new Promise<boolean>((resolve) => {
    const stop = connection.subscribe(() => {
      if (connection.get().connected) return;
      stop();
      clearTimeout(late);
      resolve(true);
    });
    const late = setTimeout(() => {
      stop();
      resolve(false);
    }, 15_000);
    disconnectElm();
  });
}

/** Opens a recording and starts it. Ends the connection, demo or car. */
export async function openRecording(id: string): Promise<boolean> {
  if (player.get().opening) return false;
  player.set({ opening: id });
  try {
    const { recording, series } = await invoke<Loaded>("recording_load", { id });
    if (!(await disconnected())) throw "The adapter is still busy. Disconnect it and try again.";
    closePlayer();
    const read = readTracks(series);
    tracks = read.tracks;
    resetReadings();
    openRecorded(read.recorded, recording.lengthMs);
    savedMarkers = recording.markers;
    markers.set({ list: recording.markers, naming: null });
    player.set({ open: recording, speed: 1 });
    feed();
    play();
    return true;
  } catch (error) {
    problem("recordings", "Couldn't open the recording.")(error);
    return false;
  } finally {
    player.set({ opening: null });
  }
}

export function closePlayer() {
  if (!player.get().open) return;
  pause();
  player.set({ open: null });
  tracks = [];
  savedMarkers = [];
  markers.set({ list: savedMarkers, naming: null });
  closeRecorded();
  resetReadings();
}

connection.subscribe(() => {
  const { connected } = connection.get();
  // A car takes over from a recording.
  if (connected && player.get().open) closePlayer();
  // The backend has ended it, and says so next (recording-ended).
  if (!connected && recorder.get().active) {
    recorder.set({ active: null });
    onScreen.set({ recording: null });
  }
});
