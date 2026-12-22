// Computers: the car's control units as they hang off the diagnostic bus,
// on the left, and the one picked beside them, with its readings in the rows
// Maker readings uses. One click or an arrow key changes computer; there is
// nothing to open and close.

import { Plug, Sparkles } from "lucide-react";
import { useEffect, useState, type KeyboardEvent } from "react";
import { CheckProgress } from "../components/CheckProgress";
import { LearnBar } from "../components/LearnBar";
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import { computersOf, type Computer } from "../state/computers";
import { connection } from "../state/connection";
import { isMeasured } from "../state/blocks";
import { learning, startLearning, stopLearning, type Verdict } from "../state/learn";
import { checkCar, maker, stopCheck, type MakerReading } from "../state/maker";
import { reportMatches, useSearchQuery } from "../state/ui";
import { carName, Row, valueText } from "./MakerReadings";
import { Screen } from "./Screen";

const SCREEN = "computers";

/** The computer picked last, so it's still picked when you come back. */
let remembered: string | null = null;

type Show = "answered" | "all";

const matchText = (reading: MakerReading) => `${reading.name} ${reading.system} ${reading.technical}`.toUpperCase();

/** Whether it answered: on, off (asked, silent) or untried. While a check
 *  runs, one that hasn't answered yet is still untried. */
function standing(computer: Computer, checked: boolean, checking: boolean) {
  if (computer.answered > 0) return "on";
  return checked && !checking ? "off" : "untried";
}

function statusText(computer: Computer, checked: boolean, checking: boolean) {
  const total = computer.readings.length;
  const of = `${computer.answered} of ${total} reading${total === 1 ? "" : "s"}`;
  // What a check found is kept between runs, so it's said as what happened.
  if (checking) return computer.answered > 0 ? `Answering · ${of} so far` : "Waiting for it to answer";
  if (computer.answered > 0) return `Answered the last check · ${of}`;
  if (checked) return "Didn't answer the last check";
  return `Not checked yet · ${total} reading${total === 1 ? "" : "s"} to try`;
}

/** While learning, what an unnamed value seems to be so far. */
function hintFor(verdict: Verdict | undefined, reading: MakerReading) {
  if (!verdict || reading.confidence === "learned") return undefined;
  if (verdict.state === "maybe") return `Could be ${verdict.names.slice(0, 2).join(" or ")}`;
  return undefined;
}

export function Computers() {
  const { car, answered, values, live, check, tried } = useStore(maker, (s) => s);
  const session = useStore(learning, (s) => s.session);
  const verdicts = useStore(learning, (s) => s.verdicts);
  const connected = useStore(connection, (s) => s.connected);
  const demo = useStore(connection, (s) => s.demo);
  const quiet = useStore(connection, (s) => s.vehicleQuiet);
  const query = useSearchQuery(SCREEN);
  const [picked, setPicked] = useState<string | null>(remembered);
  const [chosen, setChosen] = useState<Show | null>(null);

  // While checking, a computer lights up as soon as one of its readings answers.
  const heard = check ? new Set([...(answered ?? []), ...[...values].flatMap(([id, value]) => (value ? [id] : []))]) : answered;
  const computers = computersOf(car, heard);
  const checked = answered !== null;
  const checking = check !== null;
  const count = new Map(computers.map((c) => [c.key, query ? c.readings.filter((r) => matchText(r).includes(query)).length : c.readings.length]));
  const selected = computers.find((c) => c.key === picked) ?? computers[0] ?? null;

  const pick = (key: string) => {
    remembered = key;
    setPicked(key);
    document.getElementById(`cmp-${key}`)?.scrollIntoView({ block: "nearest" });
  };

  // A search that finds nothing on this computer moves to one where it does.
  useEffect(() => {
    if (!query || !selected || count.get(selected.key)) return;
    const found = computers.find((c) => count.get(c.key));
    if (found) pick(found.key);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query]);

  const matches = query ? [...count.values()].reduce((a, b) => a + b, 0) : computers.length;
  useEffect(() => reportMatches(SCREEN, matches), [matches, query]);

  const onKeys = (event: KeyboardEvent) => {
    if (!selected) return;
    const at = computers.indexOf(selected);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: computers.length - 1 }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    const next = computers[Math.max(0, Math.min(computers.length - 1, to))];
    if (next) pick(next.key);
  };

  // Its answered readings first, once there are any.
  const show: Show = chosen ?? (checked && !checking && selected && selected.answered > 0 ? "answered" : "all");
  // Who it is goes in its heading, and its faults above its readings.
  const said = (system: string) =>
    [...new Set((selected?.readings ?? []).filter((r) => r.system === system).map((r) => values.get(r.id)?.text).filter((text): text is string => Boolean(text)))];
  const about = said("Identification");
  const faults = said("Faults").flatMap((text) => text.split("\n"));
  const faultless = faults.length > 0 && faults.every((line) => line === "None stored");
  const rows = (selected?.readings ?? []).filter(
    (r) => r.system !== "Identification" && r.system !== "Faults" && (show === "all" || heard?.has(r.id)) && matchText(r).includes(query),
  );
  rows.sort((a, b) => Number(heard?.has(b.id) ?? false) - Number(heard?.has(a.id) ?? false));
  const systems = new Map<string, MakerReading[]>();
  for (const r of rows) systems.set(r.system, [...(systems.get(r.system) ?? []), r]);

  const answering = computers.filter((c) => c.answered > 0).length;
  let summary = "The control modules in your car, and what each one reports";
  if (check) summary = car ? `Checking your ${carName(car)}` : "Checking";
  else if (car) {
    const of = `${computers.length} module${computers.length === 1 ? "" : "s"}`;
    // Remembered from before when not connected: nothing is being asked now.
    if (connected) summary = `${carName(car)}. ${checked ? `${answering} of ${of} answered the last check` : `${of} to try`}`;
    else if (checked) summary = `${carName(car)}. Not connected, showing the last check: ${answering} of ${of} answered`;
    else summary = `${carName(car)}. Not connected. ${of} to try once you are`;
  }

  const cannot = !car || !connected || quiet || demo;
  // Blocks the car answered: the values there are to learn.
  const learnable = [...(answered ?? [])].filter(isMeasured);
  let empty = "";
  if (!car) empty = "No car yet. Connect to read its VIN, or choose it on Manufacturer PIDs.";
  else if (computers.length === 0) empty = "There are no readings for this make yet.";

  return (
    <Screen id={SCREEN}>
      <div className="screen-label">Control modules</div>
      <div className="connection-details" role="status">
        {summary}
      </div>

      {car && (
        <div className="pid-toolbar">
          {session ? null : check ? (
            <button className="btn" onClick={stopCheck}>
              Stop
            </button>
          ) : (
            <button className="btn primary" disabled={cannot} onClick={() => checkCar()}>
              {checked ? "Check again" : "Check my car"}
            </button>
          )}
          {/* Check again only asks what answered before. */}
          {!check && !session && tried.length > 0 && (
            <button className="btn" disabled={cannot} title="Also asks for what your car didn't answer before" onClick={() => checkCar(true)}>
              Check everything
            </button>
          )}
          {session ? (
            <button className="btn" onClick={stopLearning}>
              Stop learning
            </button>
          ) : (
            !check &&
            learnable.length > 0 && (
              <button
                className="btn learn-start"
                disabled={cannot}
                title="Reads your car's blocks next to the standard readings, and names the values that match one. Best with the engine running."
                onClick={() => startLearning(learnable)}
              >
                <Sparkles size={14} strokeWidth={2} />
                Learn names
              </button>
            )
          )}
        </div>
      )}
      {session ? <LearnBar /> : <CheckProgress />}
      {!session && !check && <LearnBar />}

      {empty ? (
        <div className="monitor-empty">{empty}</div>
      ) : (
        <div className={connected ? "cmp" : "cmp offline"}>
          <div className="cmp-net">
            <div className="cmp-port">
              <Plug size={15} strokeWidth={1.9} />
              Diagnostic port{connected ? "" : " · not connected"}
            </div>
            <div
              className="cmp-nodes"
              role="listbox"
              aria-label="Control modules"
              tabIndex={0}
              aria-activedescendant={selected ? `cmp-${selected.key}` : undefined}
              onKeyDown={onKeys}
              ref={scrollFade}
            >
              {computers.map((c) => {
                const n = count.get(c.key) ?? 0;
                return (
                  <div
                    key={c.key}
                    id={`cmp-${c.key}`}
                    role="option"
                    aria-selected={c === selected}
                    title={statusText(c, checked, checking)}
                    className={["cmp-node", c === selected && "selected", query && !n && "dim"].filter(Boolean).join(" ")}
                    onClick={() => pick(c.key)}
                  >
                    <span className={`cmp-dot ${standing(c, checked, checking)}`} />
                    <span className="cmp-node-text">
                      <span className="cmp-node-name">{c.name}</span>
                      <span className="cmp-node-address">{c.addresses.join(" · ")}</span>
                    </span>
                    <span className="cmp-node-count">{query ? n : checked || checking ? `${c.answered}/${c.readings.length}` : c.readings.length}</span>
                  </div>
                );
              })}
            </div>
          </div>

          {selected && (
            <div className="cmp-detail">
              <div className="cmp-head">
                <div className="cmp-head-text">
                  <div className="cmp-title">{selected.name}</div>
                  <div className="cmp-facts">
                    <span>
                      <span className={`cmp-dot ${standing(selected, checked, checking)}`} />
                      {statusText(selected, checked, checking)}
                    </span>
                    {selected.ways.map((way) => (
                      <span key={way.address} className="cmp-way">
                        <code>{way.address}</code> {way.protocol}
                      </span>
                    ))}
                  </div>
                  {about.length > 0 && <div className="cmp-about">{about.join(" · ")}</div>}
                </div>
                {checked && (
                  <div className="pid-filters">
                    {(["answered", "all"] as Show[]).map((s) => (
                      <button key={s} className={show === s ? "pid-filter active" : "pid-filter"} aria-pressed={show === s} onClick={() => setChosen(s)}>
                        {s === "answered" ? "Answered" : "All"}
                        <span className="pid-filter-count">{s === "answered" ? selected.answered : selected.readings.length}</span>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div className="maker-list fades" ref={scrollFade}>
                {faults.length > 0 && !query && (
                  <section className="cmp-faults">
                    <div className="agent-heading">Stored faults</div>
                    {faultless ? (
                      <div className="cmp-fault none">None stored</div>
                    ) : (
                      faults
                        .filter((line) => line !== "None stored")
                        .map((line) => {
                          // Its number, what it is, then how it stands
                          const [code, what, ...state] = line.split(" · ");
                          return (
                            <div key={line} className="cmp-fault">
                              <code>{code}</code>
                              <span>
                                {what}
                                {state.length > 0 && <small>{state.join(" · ")}</small>}
                              </span>
                            </div>
                          );
                        })
                    )}
                  </section>
                )}
                {[...systems].map(([system, readings]) => (
                  <section key={system}>
                    {/* Only worth saying when its readings come in more than one kind. */}
                    {systems.size > 1 && <div className="agent-heading">{system}</div>}
                    <div className="maker-rows">
                      {readings.map((reading) => (
                        <Row
                          key={reading.id}
                          reading={reading}
                          value={valueText(values.get(reading.id))}
                          live={live.includes(reading.id)}
                          hint={hintFor(verdicts.get(reading.id), reading)}
                        />
                      ))}
                    </div>
                  </section>
                ))}
                {rows.length === 0 && (
                  <div className="monitor-empty">
                    {query ? "No matches on this module." : show === "answered" ? "It didn't answer any of these at the last check." : "No readings for this module."}
                  </div>
                )}
              </div>
            </div>
          )}
        </div>
      )}
    </Screen>
  );
}
