// Recordings: what was read on a drive or a test, to play back through
// Spaces, Live data and Graphs. They stay on this computer.

import { Circle, Pencil, Play, Square, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { scrollFade } from "../../src/lib/scrollFade";
import { useStore } from "../../src/lib/store";
import { Screen } from "../../src/screens/Screen";
import { connection } from "../../src/state/connection";
import { reportMatches, ui, useSearchQuery } from "../../src/state/ui";
import { duration } from "../space/markers";
import { deleteRecording, loadRecordings, openRecording, player, recorder, recordings, renameRecording, startRecording, stopRecording, type Recording } from "../space/recordings";
import { cars, carName, carTitle } from "./cars";
import { Dialog } from "./Dialog";
import { library } from "./library";
import { openPage, openSpace } from "./nav";
import { RenameField } from "./SpaceMenu";

function recordedCar(recording: Recording) {
  const known = cars.get().list.find((car) => car.id === recording.carId);
  if (known) return carTitle(known);
  if (recording.car?.make) return carName(recording.car);
  return recording.example ? "Demo" : "Unknown vehicle";
}

export const recordingTitle = (recording: Recording) => recording.name || recordedCar(recording);

export const recordedOn = (recording: Recording) =>
  new Date(recording.startedAt).toLocaleString([], { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });

const count = (n: number, what: string) => `${n} ${what}${n === 1 ? "" : "s"}`;

/** Plays it where its readings can be seen: the car's own Space, else the one
 *  used last, else Live data. */
async function start(recording: Recording) {
  if (!(await openRecording(recording.id))) return;
  const { spaces } = library.get();
  const own = cars.get().list.find((car) => car.id === recording.carId)?.openSpace;
  const space = spaces.find((one) => one.id === own) ?? [...spaces].sort((a, b) => b.openedAt - a.openedAt)[0];
  if (space) openSpace(space.id);
  else openPage("dashboard");
}

export function RecordingsPage() {
  const onPage = useStore(ui, (s) => s.screen === "recordings");
  const list = useStore(recordings, (s) => s.list);
  const problem = useStore(recordings, (s) => s.problem);
  const connected = useStore(connection, (s) => s.connected);
  const demo = useStore(connection, (s) => s.demo);
  const active = useStore(recorder, (s) => s.active !== null);
  const busy = useStore(recorder, (s) => s.busy);
  const opening = useStore(player, (s) => s.opening);
  useStore(cars, (s) => s.list);
  const q = useSearchQuery("recordings");
  const shown = (list ?? []).filter((one) => `${recordingTitle(one)} ${recordedCar(one)} ${recordedOn(one)}`.toUpperCase().includes(q));
  useEffect(() => reportMatches("recordings", shown.length), [shown.length, q]);
  useEffect(() => {
    if (onPage) void loadRecordings();
  }, [onPage]);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [deleting, setDeleting] = useState<Recording | null>(null);
  const [leaving, setLeaving] = useState<Recording | null>(null);

  return (
    <Screen id="recordings">
      {deleting && (
        <Dialog title="Delete this recording?" close={() => setDeleting(null)}>
          <p>
            {recordingTitle(deleting)}, {recordedOn(deleting)}. It can't be restored.
          </p>
          <footer>
            <button className="btn" data-focus onClick={() => setDeleting(null)}>
              Cancel
            </button>
            <button
              className="btn danger"
              onClick={() => {
                void deleteRecording(deleting.id);
                setDeleting(null);
              }}
            >
              Delete
            </button>
          </footer>
        </Dialog>
      )}
      {leaving && (
        <Dialog title="Disconnect to play this?" close={() => setLeaving(null)}>
          <p>OBDium can't read your car and play a recording at the same time.{active && " The recording you're making will be saved."}</p>
          <footer>
            <button className="btn" onClick={() => setLeaving(null)}>
              Stay connected
            </button>
            <button
              className="btn primary"
              data-focus
              onClick={() => {
                void start(leaving);
                setLeaving(null);
              }}
            >
              Disconnect and play
            </button>
          </footer>
        </Dialog>
      )}
      <div className="sp-page">
        <div className="sp-head caps">
          <div>
            <h1>Recordings</h1>
            <p>Play back a drive as if you were still connected</p>
          </div>
        </div>
        <div className="sp-toolbar">
          {active ? (
            <button className="btn sb-recording" disabled={busy} onClick={() => void stopRecording()}>
              <Square size={11} fill="currentColor" />
              Stop recording
            </button>
          ) : (
            <button className="btn" disabled={busy || !connected} onClick={() => void startRecording()}>
              <Circle size={11} fill="currentColor" className="sb-dot" />
              Record
            </button>
          )}
          <span className="sp-link">{!connected ? "Connect to your car to record." : active ? "It keeps every reading. Those on Spaces and graphs you open are read most often." : ""}</span>
        </div>
        <div className="sp-body fades" ref={scrollFade}>
          {problem ? (
            <div className="sp-note">Couldn't read your recordings. {problem}</div>
          ) : list === null ? null : shown.length === 0 ? (
            <div className="sp-note">{q ? "Nothing matches that." : "No recordings yet. They stay on this computer."}</div>
          ) : (
            <div className="sp-rows">
              {shown.map((one) => (
                <div className="sp-row sp-trash-row" key={one.id}>
                  <span className="sp-row-name">
                    {renaming === one.id ? (
                      <RenameField
                        label="Recording name"
                        name={one.name}
                        placeholder={recordedCar(one)}
                        onDone={(name) => {
                          setRenaming(null);
                          if (name !== null && name.trim() !== one.name) void renameRecording(one.id, name.trim());
                        }}
                      />
                    ) : (
                      <span className="sb-two">
                        <b title={recordingTitle(one)}>{recordingTitle(one)}</b>
                        <small>
                          {recordedOn(one)}
                          {one.name && ` · ${recordedCar(one)}`}
                          {one.example && " · Example data"}
                        </small>
                      </span>
                    )}
                  </span>
                  <span className="sp-row-meta">{one.markers.length > 0 && count(one.markers.length, "marker")}</span>
                  <span className="sp-row-meta">{count(one.readings, "reading")}</span>
                  <span className="sp-row-meta">{duration(one.lengthMs)}</span>
                  <button className="btn" disabled={opening !== null} aria-label={`Play ${recordingTitle(one)}`} onClick={() => (connected && !demo ? setLeaving(one) : void start(one))}>
                    <Play size={13} />
                    Play
                  </button>
                  <button className="btn icon" title="Rename" aria-label={`Rename ${recordingTitle(one)}`} onClick={() => setRenaming(one.id)}>
                    <Pencil size={14} />
                  </button>
                  <button className="btn icon" title="Delete" aria-label={`Delete ${recordingTitle(one)}`} onClick={() => setDeleting(one)}>
                    <Trash2 size={14} />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </Screen>
  );
}
