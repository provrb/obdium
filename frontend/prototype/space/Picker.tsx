// Adding a widget, or changing what one reads: pick the kind, then the
// reading. Readings are searched by name, by PID ("010C") or by category,
// and each says whether this vehicle can give it before you add it.

import { Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { WidgetKind } from "../shell/library";
import { MAX_SERIES, type Widget } from "./document";
import { SOURCES, type SourceInfo } from "./sources";
import { describeState, stateOf } from "./telemetry";

export interface PickerResult {
  kind: WidgetKind;
  bindings: string[];
}

const KINDS: { kind: WidgetKind; name: string; description: string }[] = [
  { kind: "value", name: "Value", description: "One reading, large, with its lowest and highest." },
  { kind: "graph", name: "Graph", description: `Up to ${MAX_SERIES} readings over time.` },
  { kind: "gauge", name: "Gauge", description: "One reading on a dial across its range." },
  { kind: "status", name: "Status", description: "Connection, or whether the engine is running." },
  { kind: "codes", name: "Trouble codes", description: "Stored, pending and permanent codes. Reads only." },
  { kind: "notes", name: "Notes", description: "Your own notes, kept private." },
];

const accepts = (kind: WidgetKind, source: SourceInfo) =>
  kind === "status" ? source.kind === "status" : kind === "value" || kind === "gauge" || kind === "graph" ? source.kind === "number" : false;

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

  const choose = (source: SourceInfo) => {
    if (kind !== "graph") {
      onPick({ kind, bindings: [source.id] });
      return;
    }
    setChosen((current) =>
      current.includes(source.id) ? current.filter((id) => id !== source.id) : current.length < MAX_SERIES ? [...current, source.id] : current,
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
                  <input ref={field} value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search by name or PID, like 010C" />
                </label>
                <div className="pk-list">
                  {list.length === 0 && <div className="pk-none">No readings match.</div>}
                  {list.map((source) => {
                    const state = stateOf(source.id);
                    const unavailable = state.kind === "unsupported";
                    const on = chosen.includes(source.id);
                    return (
                      <button key={source.id} className={"pk-source" + (on ? " on" : "")} onClick={() => choose(source)}>
                        {kind === "graph" && <i className="pk-check">{on ? chosen.indexOf(source.id) + 1 : ""}</i>}
                        <span className="pk-name">
                          {source.name}
                          {source.provenance === "derived" && <em>Derived</em>}
                        </span>
                        <span className="pk-tech">{source.technical}</span>
                        <span className={"pk-state" + (unavailable ? " off" : "")}>{describeState(state).label}</span>
                      </button>
                    );
                  })}
                </div>
              </>
            ) : (
              <div className="pk-none">
                {kind === "notes" ? "Notes start empty. They stay private unless you choose to share them." : "Shows the codes from the last scan. It never clears them."}
              </div>
            )}
          </div>
        </div>
        {(kind === "graph" || !needsSource) && (
          <div className="pk-foot">
            {kind === "graph" && (
              <span>
                {chosen.length} of {MAX_SERIES} chosen
              </span>
            )}
            <button className="btn" onClick={onClose}>
              Cancel
            </button>
            <button
              className="btn primary"
              disabled={kind === "graph" && chosen.length === 0}
              onClick={() => onPick({ kind, bindings: kind === "graph" ? chosen : [] })}
            >
              {mode === "add" ? "Add" : "Save"}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
