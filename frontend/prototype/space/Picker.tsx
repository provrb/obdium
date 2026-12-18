// Adding a widget, or changing what one reads: pick the kind, then the
// reading. Readings are searched by name, by PID ("010C") or by category,
// and each shows its value now, or says why there isn't one. While it is
// open the car is asked for every reading it has, as on Live data.

import { Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { WidgetKind } from "../shell/library";
import { scrollFade } from "../../src/lib/scrollFade";
import { useModal } from "../shell/useModal";
import { MAX_ROWS, MAX_SERIES, type Widget } from "./document";
import { showList } from "../../src/state/demand";
import { formatValue, makerSources, SOURCES, type SourceInfo } from "./sources";
import { useStore } from "../../src/lib/store";
import { hasReading, KIND_NAMES } from "./Widgets";
import { connectionText, describeState, engineRunning, latest, stateOf, unitOf, unsupported, useTelemetry, type SourceState } from "./telemetry";

export interface PickerResult {
  kind: WidgetKind;
  bindings: string[];
  /** Graphs: one graph per reading instead of one with every line. */
  separate?: boolean;
}

const KINDS: { kind: WidgetKind; name: string; description: string }[] = [
  { kind: "value", name: "Value", description: "One number, with low and high." },
  { kind: "graph", name: "Graph", description: `Readings over time, up to ${MAX_SERIES}.` },
  { kind: "gauge", name: "Gauge", description: "One reading on a dial." },
  { kind: "bar", name: "Bar", description: "One reading on a scale." },
  { kind: "list", name: "Readings list", description: `Up to ${MAX_ROWS} readings in rows.` },
  { kind: "status", name: "Status", description: "Connected, or engine running." },
  { kind: "codes", name: "Trouble codes", description: "Codes from your last scan." },
  { kind: "readiness", name: "Readiness", description: "Finished emissions self-tests." },
  { kind: "vehicle", name: "Vehicle", description: "The car you are connected to." },
  { kind: "tires", name: "Tire pressure", description: "The pressure at each wheel." },
  { kind: "notes", name: "Notes", description: "Text. Private by default." },
];

const NOTHING_TO_PICK: Partial<Record<WidgetKind, string>> = {
  notes: "Private unless you share it.",
  codes: "Shows the codes from your last scan. Never clears them.",
  readiness: "Shows the self-tests your car has and which have finished.",
  tires: "Shows the pressure at each wheel, if your car's maker readings have it. Not every car sends it.",
  vehicle: "Shows the year, make, model and VIN. They are never saved in the Space.",
};

const lacking = (source: SourceInfo, missing: Set<string>) => missing.has(source.id);

const accepts = (kind: WidgetKind, source: SourceInfo) =>
  kind === "status"
    ? source.kind === "status"
    : // A reading in words has no line to draw and no place on a dial.
      source.kind === "number" && (kind === "value" || kind === "list" || ((kind === "gauge" || kind === "bar" || kind === "graph") && !source.states));

/** What a row says on its right: the value when there is one, otherwise
 *  the reason there isn't. */
export function Reading({ source, state }: { source: SourceInfo; state: SourceState }) {
  if (source.kind === "status" && state.kind === "live") {
    let text = connectionText();
    if (source.id === "vehicle.engine_running") {
      const running = engineRunning();
      text = running === null ? "Unknown" : running ? "Running" : "Off";
    }
    return <span className="pk-state value">{text}</span>;
  }
  const value = state.kind === "live" || state.kind === "stale" ? latest(source.id) : null;
  if (value !== null) {
    return (
      <span className={"pk-state value" + (state.kind === "stale" ? " stale" : "")} title={state.kind === "stale" ? describeState(state).label : "Latest reading"}>
        {formatValue(source, value, unitOf(source.id))}
        {!source.states && <small>{unitOf(source.id)}</small>}
      </span>
    );
  }
  // Nothing is reading it right now: the vehicle can give it, we just
  // haven't asked.
  if (state.kind === "waiting") return <span className="pk-state">Not read yet</span>;
  return <span className="pk-state">{describeState(state).label}</span>;
}

export function Picker({
  mode,
  widget,
  onPick,
  onClose,
}: {
  mode: "add" | "change";
  widget?: Widget;
  onPick: (result: PickerResult) => void;
  onClose: () => void;
}) {
  const [kind, setKind] = useState<WidgetKind>(widget?.kind ?? "value");
  const [query, setQuery] = useState("");
  const [chosen, setChosen] = useState<string[]>(widget?.kind === "graph" || widget?.kind === "list" ? widget.bindings : []);
  const [separate, setSeparate] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const needsSource = hasReading(kind);
  // These hold several readings: pick them, then Add.
  const several = kind === "graph" || kind === "list";
  const most = kind === "list" ? MAX_ROWS : MAX_SERIES;

  useModal(box, onClose);
  useEffect(() => field.current?.focus(), []);

  const q = query.trim().toLowerCase();
  const missing = useStore(unsupported, (s) => s.ids);
  const offered = useStore(makerSources, (s) => s.offered);
  const list = useMemo(
    () =>
      [...SOURCES, ...offered].filter((source) => accepts(kind, source))
        .filter((source) => !q || `${source.name} ${source.technical} ${source.category} ${source.id}`.toLowerCase().includes(q))
        // What this car can't give goes last.
        .sort((a, b) => Number(lacking(a, missing)) - Number(lacking(b, missing))),
    [kind, q, missing, offered],
  );
  useEffect(() => (needsSource ? showList() : undefined), [needsSource]);
  // Re-renders as those readings change, at most once a frame.
  useTelemetry(useMemo(() => (needsSource ? [...list.map((source) => source.id), "obd.01.0C"] : []), [list, needsSource]));

  const choose = (source: SourceInfo) => {
    if (!several) {
      onPick({ kind, bindings: [source.id] });
      return;
    }
    // Separate graphs aren't limited by how many lines fit on one.
    const limit = separate ? 12 : most;
    setChosen((current) =>
      current.includes(source.id) ? current.filter((id) => id !== source.id) : current.length < limit ? [...current, source.id] : current,
    );
  };

  return (
    <div className="pk-backdrop" onPointerDown={(event) => event.target === event.currentTarget && onClose()}>
      <div className="pk" ref={box} role="dialog" aria-modal="true" aria-label={mode === "add" ? "Add widget" : "Change reading"}>
        <div className="pk-head">
          <b>{mode === "add" ? "Add widget" : `Change what this ${KIND_NAMES[kind].toLowerCase()} reads`}</b>
          <button className="pk-close" onClick={onClose} aria-label="Close">
            <X size={15} />
          </button>
        </div>
        <div className="pk-main">
          {mode === "add" && (
            <div className="pk-kinds fades" ref={scrollFade} role="radiogroup" aria-label="Kind of widget">
              {KINDS.map((k) => (
                <button
                  key={k.kind}
                  role="radio"
                  aria-checked={k.kind === kind}
                  className={k.kind === kind ? "on" : ""}
                  onClick={() => {
                    setKind(k.kind);
                    setChosen([]);
                    setSeparate(false);
                  }}
                >
                  <b>{k.name}</b>
                  <span>{k.description}</span>
                </button>
              ))}
            </div>
          )}
          <div className="pk-sources">
            {needsSource ? (
              <>
                <label className="pk-search">
                  <Search size={14} />
                  <input ref={field} value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search a name or PID, like 010C" aria-label="Search readings" />
                </label>
                <div className="pk-list fades" ref={scrollFade}>
                  {list.length === 0 && <div className="pk-none">Nothing matches that.</div>}
                  {list.map((source) => {
                    const state = stateOf(source.id);
                    const on = chosen.includes(source.id);
                    return (
                      <button key={source.id} className={"pk-source" + (on ? " on" : "")} aria-pressed={several ? on : undefined} onClick={() => choose(source)}>
                        {several && <i className="pk-check">{on ? chosen.indexOf(source.id) + 1 : ""}</i>}
                        <span className="pk-name">
                          {source.name}
                          {source.provenance === "derived" && <em>Derived</em>}
                        </span>
                        <span className="pk-tech">{source.technical}</span>
                        <Reading source={source} state={state} />
                      </button>
                    );
                  })}
                </div>
              </>
            ) : (
              <div className="pk-none">
                {NOTHING_TO_PICK[kind]}
              </div>
            )}
          </div>
        </div>
        {(several || !needsSource) && (
          <div className="pk-foot">
            {several && (
              <span role="status">
                {chosen.length === 0
                  ? `Pick up to ${most} readings`
                  : kind === "list"
                    ? `${chosen.length} of ${MAX_ROWS} readings`
                    : separate
                    ? `${chosen.length} ${chosen.length === 1 ? "graph" : "graphs"}, one reading each`
                    : `${chosen.length} of ${MAX_SERIES} ${chosen.length === 1 ? "reading" : "readings"} on one graph`}
              </span>
            )}
            {kind === "graph" && mode === "add" && (
              // How several readings are shown: together, or a graph each.
              <div className="pk-layout" role="radiogroup" aria-label="Show the readings">
                {[
                  { on: false, label: "One graph" },
                  { on: true, label: "Separate graphs" },
                ].map((option) => (
                  <button
                    key={option.label}
                    role="radio"
                    aria-checked={separate === option.on}
                    className={separate === option.on ? "on" : ""}
                    onClick={() => {
                      setSeparate(option.on);
                      if (!option.on) setChosen((current) => current.slice(0, MAX_SERIES));
                    }}
                  >
                    {option.label}
                  </button>
                ))}
              </div>
            )}
            <button className="btn" onClick={onClose}>
              Cancel
            </button>
            <button
              className="btn primary"
              disabled={several && chosen.length === 0}
              onClick={() => onPick({ kind, bindings: several ? chosen : [], separate: kind === "graph" && separate })}
            >
              {mode === "add" ? (kind === "graph" && separate && chosen.length > 1 ? `Add ${chosen.length} graphs` : "Add") : "Save"}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
