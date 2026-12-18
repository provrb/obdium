// The bar along the bottom of the window. While connected it holds the last
// ten minutes, to look back over, with Mark and Record. In demo mode it says
// so and has the way out. Playing a recording, it is the player.

import { Bookmark, Circle, List, Pause, Pencil, Play, Square, Trash2 } from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { Select } from "../../src/components/Select";
import { scrollFade } from "../../src/lib/scrollFade";
import { useStore } from "../../src/lib/store";
import { connection, disconnectElm } from "../../src/state/connection";
import { notify } from "../../src/state/notifications";
import { ui } from "../../src/state/ui";
import { canMark, duration, mark, markers, momentText, removeMarker, setNote } from "../space/markers";
import { closePlayer, pause, play, player, recorder, startRecording, stopRecording } from "../space/recordings";
import { HISTORY_MS, historyEnd, historyStart, lookAt, now, useTelemetry, view } from "../space/telemetry";
import { Dialog } from "./Dialog";
import { nav } from "./nav";
import { recordingTitle } from "./RecordingsPage";

const NOTHING: string[] = [];

/** Marks this moment and offers to say what it was. */
export function markNow() {
  const marker = mark();
  if (!marker) return;
  notify({
    key: "marker",
    kind: "done",
    // Some clocks end in a full stop of their own: "2:42 p.m."
    text: `Marked at ${momentText(marker.t)}`.replace(/\.?$/, "."),
    action: { label: "Add a note", run: () => markers.set({ naming: marker.id }) },
  });
}

function NoteDialog() {
  const id = useStore(markers, (s) => s.naming);
  const marker = useStore(markers, (s) => s.list.find((one) => one.id === s.naming));
  const close = () => markers.set({ naming: null });
  const [note, setText] = useState("");
  useEffect(() => setText(marker?.note ?? ""), [id]);
  if (!marker) return null;
  return (
    <Dialog title={`Marker at ${momentText(marker.t)}`} close={close}>
      <form
        id="marker-note"
        className="sb-note"
        onSubmit={(event) => {
          event.preventDefault();
          setNote(marker.id, note);
          close();
        }}
      >
        <input className="ws-field" data-focus aria-label="Note" value={note} maxLength={200} placeholder="What happened?" onChange={(event) => setText(event.target.value)} />
      </form>
      <footer>
        <button className="btn" onClick={close}>
          Cancel
        </button>
        <button className="btn primary" type="submit" form="marker-note">
          Save
        </button>
      </footer>
    </Dialog>
  );
}

/** Pixels from a marker at which a click goes to the marker itself. */
const SNAP = 6;

function Timeline() {
  useTelemetry(NOTHING);
  const list = useStore(markers, (s) => s.list);
  const open = useStore(player, (s) => s.open);
  const track = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<number | null>(null);

  const end = historyEnd();
  const length = open ? Math.max(1, end) : HISTORY_MS;
  const start = end - length;
  const first = historyStart() ?? end;
  const at = now();
  const share = (t: number) => Math.max(0, Math.min(1, (t - start) / length));
  const left = (t: number) => `${share(t) * 100}%`;
  const shown = list.filter((marker) => marker.t >= first && marker.t <= end);

  /** The moment under the pointer, or the marker it is on. */
  const under = (event: ReactPointerEvent, snap: boolean) => {
    const box = track.current!.getBoundingClientRect();
    const x = event.clientX - box.left;
    const near = shown.find((marker) => Math.abs(share(marker.t) * box.width - x) <= SNAP);
    if (snap && near) return near.t;
    return Math.max(first, Math.min(end, start + (x / box.width) * length));
  };
  const onKeyDown = (event: ReactKeyboardEvent) => {
    const step: Record<string, number> = { ArrowLeft: -5000, ArrowDown: -5000, ArrowRight: 5000, ArrowUp: 5000, PageDown: -30_000, PageUp: 30_000 };
    if (event.key === "Home") lookAt(first);
    else if (event.key === "End") lookAt(open ? end : null);
    else if (step[event.key]) lookAt(at + step[event.key]);
    else return;
    event.preventDefault();
  };
  const hovered = hover === null ? null : shown.find((marker) => marker.t === hover);

  return (
    <div className="sb-time">
      {!open && <span className="sb-end">10 min</span>}
      <div
        className="sb-track"
        ref={track}
        role="slider"
        tabIndex={0}
        aria-label={open ? "Position in the recording" : "Look back"}
        aria-valuemin={0}
        aria-valuemax={Math.round((end - first) / 1000)}
        aria-valuenow={Math.round((at - first) / 1000)}
        aria-valuetext={open ? `${duration(at)} of ${duration(end)}` : view.get().at === null ? "Live" : `${duration(end - at)} ago`}
        onKeyDown={onKeyDown}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          lookAt(under(event, true));
        }}
        onPointerMove={(event) => {
          const held = event.currentTarget.hasPointerCapture(event.pointerId);
          const t = under(event, !held);
          setHover(t);
          if (held) lookAt(t);
        }}
        onPointerLeave={() => setHover(null)}
      >
        <span className="sb-line" />
        <span className="sb-line has" style={{ left: left(first), width: `${(share(open ? at : end) - share(first)) * 100}%` }} />
        {shown.map((marker) => (
          <i key={marker.id} className="sb-tick" style={{ left: left(marker.t) }} />
        ))}
        <span className="sb-thumb" style={{ left: left(at) }} />
        {hover !== null && (
          <span className="sb-tip" style={{ left: `clamp(48px, ${left(hover)}, calc(100% - 48px))` }}>
            {momentText(hover)}
            {hovered?.note && ` · ${hovered.note}`}
          </span>
        )}
      </div>
      {/* Always there, so the line doesn't change size while it's dragged. */}
      {!open && (
        <button className="btn sb-now" disabled={view.get().at === null} title="Back to live" onClick={() => lookAt(null)}>
          Now
        </button>
      )}
    </div>
  );
}

/** Every marker, to go to, name or remove. */
function MarkerList() {
  const list = useStore(markers, (s) => s.list);
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (event: PointerEvent) => {
      if (!box.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("pointerdown", away, true);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);
  useTelemetry(NOTHING);
  const first = historyStart() ?? Infinity;
  const reachable = list.filter((marker) => marker.t >= first);
  if (!reachable.length) return null;
  return (
    <div className="sb-menu" ref={box}>
      <button className="btn" aria-expanded={open} title="Markers" aria-label={`Markers: ${reachable.length}`} onClick={() => setOpen(!open)}>
        <List size={14} />
        {reachable.length}
      </button>
      {open && (
        <div className="sb-pop fades" ref={scrollFade}>
          {reachable.map((marker) => (
            <div className="sb-marker" key={marker.id}>
              <button
                className="sb-go"
                title={marker.note || undefined}
                onClick={() => {
                  pause();
                  lookAt(marker.t);
                }}
              >
                <b>{momentText(marker.t)}</b>
                <span>{marker.note || "No note"}</span>
              </button>
              <button className="sb-small" title="Edit note" aria-label={`Edit the note at ${momentText(marker.t)}`} onClick={() => markers.set({ naming: marker.id })}>
                <Pencil size={13} />
              </button>
              <button className="sb-small" title="Remove" aria-label={`Remove the marker at ${momentText(marker.t)}`} onClick={() => removeMarker(marker.id)}>
                <Trash2 size={13} />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function MarkButton() {
  return (
    <button className="btn" onClick={markNow} title="Mark this moment (M)">
      <Bookmark size={14} />
      Mark
    </button>
  );
}

function RecordButton() {
  const active = useStore(recorder, (s) => s.active);
  const busy = useStore(recorder, (s) => s.busy);
  useTelemetry(NOTHING);
  return active ? (
    <button className="btn sb-recording" disabled={busy} onClick={() => void stopRecording()} title="Stop and save the recording">
      <Square size={11} fill="currentColor" />
      Stop
      <span>{duration(performance.now() - active.started)}</span>
    </button>
  ) : (
    <button className="btn" disabled={busy} onClick={() => void startRecording()} title="Record the readings on screen">
      <Circle size={11} fill="currentColor" className="sb-dot" />
      Record
    </button>
  );
}

const SPEEDS = [0.5, 1, 2, 4, 8].map((speed) => ({ value: String(speed), label: `${speed}×` }));

function PlayerBar() {
  const open = useStore(player, (s) => s.open)!;
  const playing = useStore(player, (s) => s.playing);
  const speed = useStore(player, (s) => s.speed);
  const at = useStore(view, (s) => s.at) ?? 0;
  return (
    <>
      <button className="btn icon" onClick={playing ? pause : play} title={playing ? "Pause (Space)" : "Play (Space)"} aria-label={playing ? "Pause" : "Play"}>
        {playing ? <Pause size={14} /> : <Play size={14} />}
      </button>
      <div className="sb-lead">
        <b>{recordingTitle(open)}</b>
        <span>
          {duration(at)} / {duration(open.lengthMs)}
          {open.example && " · Example data"}
        </span>
      </div>
      <Timeline />
      <Select className="sb-speed" label="Speed" options={SPEEDS} value={String(speed)} onChange={(value) => player.set({ speed: Number(value) })} />
      <MarkerList />
      <MarkButton />
      <button className="btn" onClick={closePlayer}>
        Close
      </button>
    </>
  );
}

function LiveBar({ timeline }: { timeline: boolean }) {
  useTelemetry(NOTHING);
  const connected = useStore(connection, (s) => s.connected);
  const demo = useStore(connection, (s) => s.demo);
  const at = useStore(view, (s) => s.at);
  const what = timeline ? "Live" : "Recording";
  const about = timeline ? "Drag the line to look back" : "It's saved on this computer";
  const ago = at === null ? "" : `${duration(performance.now() - at)} ago, ${momentText(at)}`;
  return (
    <>
      <div className="sb-lead">
        <b>{demo ? "Demo mode" : at !== null ? "Looking back" : connected ? what : "Not connected"}</b>
        <span>{ago || (demo ? "Example data, not your car" : connected ? about : "Drag the line to see the last readings")}</span>
      </div>
      {timeline ? <Timeline /> : <span className="sb-space" />}
      {timeline && <MarkerList />}
      {timeline && canMark() && <MarkButton />}
      {connected && <RecordButton />}
      {demo && (
        <button className="btn" onClick={disconnectElm}>
          Leave demo
        </button>
      )}
    </>
  );
}

const busyElsewhere = (event: KeyboardEvent) =>
  event.ctrlKey ||
  event.metaKey ||
  event.altKey ||
  event.repeat ||
  nav.get().paletteOpen ||
  !!document.querySelector("dialog[open], .pk-backdrop") ||
  !!(event.target as HTMLElement).closest("input, textarea, select, [contenteditable]");

export function SessionBar() {
  const screen = useStore(ui, (s) => s.screen);
  const connected = useStore(connection, (s) => s.connected);
  const demo = useStore(connection, (s) => s.demo);
  const playing = useStore(player, (s) => s.open !== null);
  const recording = useStore(recorder, (s) => s.active !== null);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (busyElsewhere(event)) return;
      if (event.key.toLowerCase() === "m" && canMark()) {
        event.preventDefault();
        markNow();
      } else if (event.key === " " && player.get().open && !(event.target as HTMLElement).closest("button, [tabindex]:not(.sb-track)")) {
        event.preventDefault();
        if (player.get().playing) pause();
        else play();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  // The line is for screens that show readings.
  const readings = screen === "space" || screen === "dashboard" || screen === "graphs";
  useTelemetry(NOTHING);
  // Live data is emptied when the connection ends; graphs and Spaces aren't.
  const timeline = readings && (connected || (screen !== "dashboard" && historyStart() !== null));
  const shown = playing || demo || recording || timeline;
  // The other screens only know the present.
  useEffect(() => {
    if (!timeline && !playing) lookAt(null);
  }, [timeline, playing]);

  return (
    <>
      <NoteDialog />
      {shown && (
        <div className="sb" role="region" aria-label={playing ? "Player" : demo ? "Demo mode" : "Timeline"}>
          {playing ? <PlayerBar /> : <LiveBar timeline={timeline} />}
        </div>
      )}
    </>
  );
}
