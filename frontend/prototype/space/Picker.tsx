// Adding a widget, or changing what one reads: pick the kind, then the
// reading. Readings are searched by name, by PID ("010C") or by category,
// and each shows its value now when the app already has one, or says why
// not. Values come from what's already being read: opening the picker
// never asks the vehicle for anything.

import { Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { WidgetKind } from "../shell/library";
import { scrollFade } from "../../src/lib/scrollFade";
import { MAX_SERIES, type Widget } from "./document";
import { formatValue, SOURCES, type SourceInfo } from "./sources";
import { connectionText, describeState, engineRunning, latest, stateOf, unitOf, useTelemetry, type SourceState } from "./telemetry";

export interface PickerResult {
  kind: WidgetKind;
  bindings: string[];
  /** Graphs: one graph per reading instead of one with every line. */
  separate?: boolean;
}

const KINDS: { kind: WidgetKind; name: string; description: string }[] = [
  { kind: "value", name: "Value", description: "One big number, plus its high and low." },
  { kind: "graph", name: "Graph", description: `Watch it change over time. Up to ${MAX_SERIES} on one graph.` },
  { kind: "gauge", name: "Gauge", description: "One reading on a dial." },
  { kind: "status", name: "Status", description: "Connected or not, engine running or not." },
  { kind: "codes", name: "Trouble codes", description: "Your trouble codes. Just reads them." },
  { kind: "notes", name: "Notes", description: "Write whatever. Private unless you share it." },
];

const accepts = (kind: WidgetKind, source: SourceInfo) =>
  kind === "status" ? source.kind === "status" : kind === "value" || kind === "gauge" || kind === "graph" ? source.kind === "number" : false;

/** What a row says on its right: the value when there is one, otherwise
 *  the reason there isn't. */
function Reading({ source, state }: { source: SourceInfo; state: SourceState }) {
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
        {formatValue(source, value)}
        <small>{unitOf(source.id)}</small>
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
  const [chosen, setChosen] = useState<string[]>(widget?.kind === "graph" ? widget.bindings : []);
  const [separate, setSeparate] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const needsSource = kind !== "notes" && kind !== "codes";

  useEffect(() => {
    field.current?.focus();
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const q = query.trim().toLowerCase();
  const list = useMemo(
    () =>
      SOURCES.filter((source) => accepts(kind, source)).filter(
        (source) => !q || `${source.name} ${source.technical} ${source.category} ${source.id}`.toLowerCase().includes(q),
      ),
    [kind, q],
  );
  // Re-renders as those readings change, at most once a frame.
  useTelemetry(useMemo(() => (needsSource ? [...list.map((source) => source.id), "obd.01.0C"] : []), [list, needsSource]));

  const choose = (source: SourceInfo) => {
    if (kind !== "graph") {
      onPick({ kind, bindings: [source.id] });
      return;
    }
    // Separate graphs aren't limited by how many lines fit on one.
    const limit = separate ? 12 : MAX_SERIES;
    setChosen((current) =>
      current.includes(source.id) ? current.filter((id) => id !== source.id) : current.length < limit ? [...current, source.id] : current,
    );
  };

  return (
    <div className="pk-backdrop" onPointerDown={(event) => event.target === event.currentTarget && onClose()}>
      <div className="pk" role="dialog" aria-modal="true" aria-label={mode === "add" ? "Add widget" : "Change reading"}>
        <div className="pk-head">
          <b>{mode === "add" ? "Add widget" : `Change what this ${kind === "graph" ? "graph" : kind} reads`}</b>
          <button className="pk-close" onClick={onClose} aria-label="Close">
            <X size={15} />
          </button>
        </div>
        <div className="pk-main">
          {mode === "add" && (
            <div className="pk-kinds">
              {KINDS.map((k) => (
                <button
                  key={k.kind}
                  className={k.kind === kind ? "on" : ""}
                  onClick={() => {
                    setKind(k.kind);
                    setChosen([]);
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
                  <input ref={field} value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search a name or PID, like 010C" />
                </label>
                <div className="pk-list fades" ref={scrollFade}>
                  {list.length === 0 && <div className="pk-none">Nothing matches that.</div>}
                  {list.map((source) => {
                    const state = stateOf(source.id);
                    const on = chosen.includes(source.id);
                    return (
                      <button key={source.id} className={"pk-source" + (on ? " on" : "")} onClick={() => choose(source)}>
                        {kind === "graph" && <i className="pk-check">{on ? chosen.indexOf(source.id) + 1 : ""}</i>}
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
                {kind === "notes" ? "Starts empty. Stays private unless you share it." : "Shows the codes from your last scan. It never clears them."}
              </div>
            )}
          </div>
        </div>
        {(kind === "graph" || !needsSource) && (
          <div className="pk-foot">
            {kind === "graph" && (
              <span>
                {chosen.length === 0
                  ? `Pick up to ${MAX_SERIES} readings`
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
              disabled={kind === "graph" && chosen.length === 0}
              onClick={() => onPick({ kind, bindings: kind === "graph" ? chosen : [], separate: kind === "graph" && separate })}
            >
              {mode === "add" ? (kind === "graph" && separate && chosen.length > 1 ? `Add ${chosen.length} graphs` : "Add") : "Save"}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
