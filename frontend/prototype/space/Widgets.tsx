// The widgets a Space is built from. Each reads the telemetry store, and
// each says why it has nothing to show instead of showing 0.

import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useStore } from "../../src/lib/store";
import { connection } from "../../src/state/connection";
import { dtcs, scan } from "../../src/state/dtcs";
import type { Widget } from "./document";
import { formatValue, sourceInfo } from "./sources";
import {
  connectionText,
  describeState,
  engineRunning,
  explainState,
  latest,
  resolve,
  samplesOf,
  stateOf,
  unitOf,
  useTelemetry,
  type SourceState,
} from "./telemetry";

export const SERIES_COLOURS = ["var(--blue)", "var(--warn)", "var(--good)", "#a98ae6"];

function StateTag({ state }: { state: SourceState }) {
  const { label, tone } = describeState(state);
  return (
    <span className={`wd-state ${tone}`}>
      {tone !== "quiet" && <i />}
      {label}
    </span>
  );
}

function Why({ state }: { state: SourceState }) {
  const why = explainState(state);
  if (!why) return null;
  // The Space header already says the link is down or the car is quiet,
  // once; the widgets don't repeat the explanation.
  if (state.kind === "disconnected" || state.kind === "needs-vehicle")
    return (
      <div className="wd-why shared">
        <span>{why.title}</span>
      </div>
    );
  return (
    <div className="wd-why">
      <b>{why.title}</b>
      <span>{why.detail}</span>
    </div>
  );
}

function Head({ title, children }: { title: string; children?: React.ReactNode }) {
  return (
    <div className="wd-head">
      <span className="wd-title" title={title}>
        {title}
      </span>
      {children}
    </div>
  );
}

const hasValue = (state: SourceState) => state.kind === "live" || state.kind === "stale";

// ----------------------------------------------------------------- Value

function ValueWidget({ widget }: { widget: Widget }) {
  useTelemetry(widget.bindings);
  const opened = useRef(performance.now());
  const pick = resolve(widget.bindings);
  if (!pick) return <Empty widget={widget} />;
  const source = sourceInfo(pick.id)!;
  const state = stateOf(pick.id);
  const value = latest(pick.id);

  // Lowest and highest since the Space was opened.
  let min = Infinity;
  let max = -Infinity;
  for (const sample of samplesOf(pick.id)) {
    if (sample.t < opened.current || sample.v === null) continue;
    min = Math.min(min, sample.v);
    max = Math.max(max, sample.v);
  }

  return (
    <>
      <Head title={widget.label ?? source.name}>
        <StateTag state={state} />
      </Head>
      {hasValue(state) && value !== null ? (
        <div className={"wd-value" + (state.kind === "stale" ? " stale" : "")}>
          <div className="wd-number">
            {formatValue(source, value)}
            <small>{unitOf(pick.id)}</small>
          </div>
          {min <= max && (
            <div className="wd-minmax">
              <span>
                min <b>{formatValue(source, min)}</b>
              </span>
              <span>
                max <b>{formatValue(source, max)}</b>
              </span>
            </div>
          )}
        </div>
      ) : (
        <Why state={state} />
      )}
      <Foot source={pick.id} fallback={pick.fallback} candidates={widget.bindings} />
    </>
  );
}

/** Which reading it shows, and whether it fell back from the first choice. */
function Foot({ source, fallback, candidates }: { source: string; fallback: boolean; candidates: string[] }) {
  const info = sourceInfo(source);
  const first = sourceInfo(candidates[0]);
  // A fallback says what it stands in for: "010B · instead of boost pressure".
  const why = fallback && first ? `${first.name} isn't supported by this vehicle, so this shows ${info?.name.toLowerCase()}.` : undefined;
  return (
    <div className="wd-foot" title={why}>
      {info?.technical}
      {fallback && first && ` · instead of ${first.name.toLowerCase()}`}
      {info?.provenance === "derived" && " · Derived"}
    </div>
  );
}

// ----------------------------------------------------------------- Gauge

const ARC_START = 135;
const ARC_SWEEP = 270;

function polar(cx: number, cy: number, r: number, degrees: number) {
  const a = (degrees * Math.PI) / 180;
  return [cx + r * Math.cos(a), cy + r * Math.sin(a)];
}

function arc(cx: number, cy: number, r: number, from: number, to: number) {
  const [x1, y1] = polar(cx, cy, r, from);
  const [x2, y2] = polar(cx, cy, r, to);
  return `M ${x1} ${y1} A ${r} ${r} 0 ${to - from > 180 ? 1 : 0} 1 ${x2} ${y2}`;
}

function GaugeWidget({ widget }: { widget: Widget }) {
  useTelemetry(widget.bindings);
  const pick = resolve(widget.bindings);
  if (!pick) return <Empty widget={widget} />;
  const source = sourceInfo(pick.id)!;
  const state = stateOf(pick.id);
  const value = latest(pick.id);
  const [low, high] = source.range;
  const shown = hasValue(state) && value !== null;
  const share = shown ? Math.max(0, Math.min(1, (value - low) / (high - low))) : 0;

  return (
    <>
      <Head title={widget.label ?? source.name}>
        <StateTag state={state} />
      </Head>
      <div className={"wd-gauge" + (state.kind === "stale" ? " stale" : "")}>
        <svg viewBox="0 0 100 84" aria-hidden="true">
          <path d={arc(50, 50, 40, ARC_START, ARC_START + ARC_SWEEP)} className="wd-gauge-track" />
          {shown && share > 0.001 && <path d={arc(50, 50, 40, ARC_START, ARC_START + ARC_SWEEP * share)} className="wd-gauge-fill" />}
          <text x="12" y="82" className="wd-gauge-end">
            {low.toLocaleString()}
          </text>
          <text x="88" y="82" textAnchor="end" className="wd-gauge-end">
            {high.toLocaleString()}
          </text>
        </svg>
        <div className="wd-gauge-read">
          {shown ? (
            <>
              <div className="wd-number">{formatValue(source, value)}</div>
              <small>{unitOf(pick.id)}</small>
            </>
          ) : (
            <span className="wd-gauge-why">{explainState(state)?.title}</span>
          )}
        </div>
      </div>
      <Foot source={pick.id} fallback={pick.fallback} candidates={widget.bindings} />
    </>
  );
}

// ----------------------------------------------------------------- Graph

const WINDOWS = [60, 300, 600];
const windowLabel = (seconds: number) => (seconds < 120 ? "Last minute" : `Last ${seconds / 60} min`);

function GraphWidget({ widget, onWindow }: { widget: Widget; onWindow?: (seconds: number) => void }) {
  useTelemetry(widget.bindings);
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 300, h: 120 });
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => setSize({ w: entry.contentRect.width, h: entry.contentRect.height }));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const span = (widget.window ?? 60) * 1000;
  const now = performance.now();
  const ids = widget.bindings.slice(0, 4);
  const units = new Set(ids.map((id) => unitOf(id)));
  const shared = units.size === 1;

  // One range for all series when they share a unit, so two voltages are
  // comparable; otherwise each series uses its own.
  const ranges = ids.map((id) => {
    let low = Infinity;
    let high = -Infinity;
    for (const s of samplesOf(id)) {
      if (s.v === null || s.t < now - span) continue;
      low = Math.min(low, s.v);
      high = Math.max(high, s.v);
    }
    return [low, high] as [number, number];
  });
  const sharedRange: [number, number] = [Math.min(...ranges.map((r) => r[0])), Math.max(...ranges.map((r) => r[1]))];
  const pad = (r: [number, number]): [number, number] => {
    if (!isFinite(r[0])) return r;
    const extra = Math.max((r[1] - r[0]) * 0.15, Math.abs(r[1]) * 0.01, 0.05);
    return [r[0] - extra, r[1] + extra];
  };

  const lines = ids.map((id, i) => {
    const [low, high] = pad(shared ? sharedRange : ranges[i]);
    const info = sourceInfo(id);
    const gapAfter = Math.max(3000, (info?.interval ?? 1000) * 2.5);
    const paths: string[] = [];
    let current = "";
    let previous: number | null = null;
    for (const s of samplesOf(id)) {
      if (s.t < now - span - 2000) continue;
      // A missing value, or too long since the last one: lift the pen.
      if (s.v === null || (previous !== null && s.t - previous > gapAfter)) {
        if (current) paths.push(current);
        current = "";
      }
      previous = s.t;
      if (s.v === null || !isFinite(low)) continue;
      const x = ((s.t - (now - span)) / span) * size.w;
      const y = size.h - ((s.v - low) / (high - low || 1)) * size.h;
      current += `${current ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`;
    }
    if (current) paths.push(current);
    return { id, d: paths.join(" "), colour: SERIES_COLOURS[i] };
  });

  const axis = shared ? pad(sharedRange) : null;
  const firstInfo = sourceInfo(ids[0]);
  const states = ids.map((id) => stateOf(id));
  const anyData = lines.some((line) => line.d);
  const why = states.every((s) => !hasValue(s)) ? states[0] : null;

  return (
    <>
      <Head title={widget.label ?? (ids.length > 1 ? `${firstInfo?.name} and ${ids.length - 1} more` : (firstInfo?.name ?? "Graph"))}>
        <button
          className="wd-window"
          disabled={!onWindow}
          onClick={() => onWindow?.(WINDOWS[(WINDOWS.indexOf(widget.window ?? 60) + 1) % WINDOWS.length])}
          title="Change how much history it shows"
        >
          {windowLabel(widget.window ?? 60)}
        </button>
      </Head>
      <div className="wd-plot" ref={box}>
        <svg width={size.w} height={size.h} aria-hidden="true">
          {[0.25, 0.5, 0.75].map((f) => (
            <line key={f} x1="0" x2={size.w} y1={size.h * f} y2={size.h * f} className="wd-grid" />
          ))}
          {lines.map((line) => (
            <path key={line.id} d={line.d} stroke={line.colour} className="wd-line" />
          ))}
        </svg>
        {axis && isFinite(axis[0]) && firstInfo && (
          <div className="wd-axis">
            <span>{formatValue(firstInfo, axis[1])}</span>
            <span>{formatValue(firstInfo, axis[0])}</span>
          </div>
        )}
        {!anyData && why && (
          <div className="wd-plot-why">
            <Why state={why} />
          </div>
        )}
      </div>
      <div className="wd-legend">
        {ids.map((id, i) => {
          const info = sourceInfo(id);
          const state = states[i];
          const value = latest(id);
          return (
            <span key={id} className={hasValue(state) ? "" : "off"} title={info?.technical}>
              <i style={{ background: SERIES_COLOURS[i] }} />
              {info?.name}
              <b>{hasValue(state) && value !== null && info ? `${formatValue(info, value)} ${unitOf(id)}` : describeState(state).label}</b>
            </span>
          );
        })}
      </div>
    </>
  );
}

// ----------------------------------------------------------------- Status

function StatusWidget({ widget }: { widget: Widget }) {
  useTelemetry(["obd.01.0C"]);
  useStore(connection, (s) => `${s.connected}${s.vehicleQuiet}${s.demo}`);
  const id = widget.bindings[0] ?? "adapter.connection";
  const source = sourceInfo(id);
  let text: string;
  let tone: "good" | "warn" | "quiet";
  let state: SourceState | null = null;
  if (id === "vehicle.engine_running") {
    state = stateOf(id);
    const running = engineRunning();
    text = running === null ? "Unknown" : running ? "Running" : "Off";
    tone = running ? "good" : "quiet";
  } else {
    text = connectionText();
    tone = text === "Connected" || text === "Demo mode" ? "good" : text === "Adapter only" ? "warn" : "quiet";
  }
  return (
    <>
      <Head title={widget.label ?? source?.name ?? "Status"}>{state && state.kind !== "live" && <StateTag state={state} />}</Head>
      <div className={`wd-status ${tone}`}>
        <i />
        {text}
      </div>
      <div className="wd-foot">
        {source?.technical}
        {source?.provenance === "derived" && " · Derived"}
      </div>
    </>
  );
}

// ----------------------------------------------------------------- Notes

function NotesWidget({ widget, onText }: { widget: Widget; onText?: (text: string) => void }) {
  const [draft, setDraft] = useState(widget.text ?? "");
  useEffect(() => setDraft(widget.text ?? ""), [widget.text]);
  return (
    <>
      <Head title={widget.label ?? "Notes"}>
        <span className="wd-state quiet">Private</span>
      </Head>
      {onText ? (
        <textarea
          className="wd-notes"
          value={draft}
          maxLength={20000}
          placeholder="Write what you're checking, and what you found."
          onChange={(event) => setDraft(event.target.value)}
          onBlur={() => draft !== (widget.text ?? "") && onText(draft)}
        />
      ) : (
        // Text, never HTML: notes can come from someone else's Space.
        <div className="wd-notes">{widget.text || <span className="wd-placeholder">No notes yet.</span>}</div>
      )}
    </>
  );
}

// ---------------------------------------------------------- Trouble codes

function CodesWidget({ widget }: { widget: Widget }) {
  const s = useStore(dtcs, (d) => d);
  const link = useStore(connection, (c) => c);
  const state: SourceState = !link.connected ? { kind: "disconnected" } : link.vehicleQuiet ? { kind: "needs-vehicle" } : { kind: "live" };
  return (
    <>
      <Head title={widget.label ?? "Trouble codes"}>
        {/* Reading codes only. A Space never clears them. */}
        <button className="wd-window" disabled={state.kind !== "live" || s.scanning} onClick={scan}>
          {s.scanning ? "Scanning…" : s.scanned ? "Scan again" : "Scan"}
        </button>
      </Head>
      {state.kind !== "live" ? (
        <Why state={state} />
      ) : !s.scanned ? (
        <div className="wd-why">
          <b>Not scanned yet</b>
          <span>Scan to read stored, pending and permanent codes.</span>
        </div>
      ) : s.codes.length === 0 ? (
        <div className="wd-why">
          <b>No trouble codes</b>
          <span>The last scan found none.</span>
        </div>
      ) : (
        <div className="wd-codes">
          {s.codes.map((code) => (
            <div key={code.name + code.status} className="wd-code">
              <b>{code.name}</b>
              <span>{code.description ?? "No description"}</span>
              <em className={code.status.toLowerCase()}>{code.status.charAt(0) + code.status.slice(1).toLowerCase()}</em>
            </div>
          ))}
        </div>
      )}
    </>
  );
}

function Empty({ widget }: { widget: Widget }) {
  return (
    <>
      <Head title={widget.label ?? "Widget"} />
      <div className="wd-why">
        <b>No reading chosen</b>
        <span>Edit the Space to pick one.</span>
      </div>
    </>
  );
}

export function WidgetBody({
  widget,
  onWindow,
  onText,
}: {
  widget: Widget;
  onWindow?: (seconds: number) => void;
  onText?: (text: string) => void;
}) {
  switch (widget.kind) {
    case "value":
      return <ValueWidget widget={widget} />;
    case "gauge":
      return <GaugeWidget widget={widget} />;
    case "graph":
      return <GraphWidget widget={widget} onWindow={onWindow} />;
    case "status":
      return <StatusWidget widget={widget} />;
    case "notes":
      return <NotesWidget widget={widget} onText={onText} />;
    case "codes":
      return <CodesWidget widget={widget} />;
  }
}

/** The readings a set of widgets needs: what the open Space asks the
 *  engine for. Shared readings are asked for once. */
export function demandOf(widgets: Widget[]) {
  const ids = new Set<string>();
  for (const widget of widgets) {
    if (widget.kind === "graph") widget.bindings.forEach((id) => ids.add(id));
    else if (widget.kind === "value" || widget.kind === "gauge") {
      const pick = resolve(widget.bindings);
      if (pick) ids.add(pick.id);
    } else if (widget.bindings[0] === "vehicle.engine_running") ids.add("obd.01.0C");
  }
  return [...ids].filter((id) => sourceInfo(id)?.kind === "number");
}

export function useDemand(widgets: Widget[]) {
  return useMemo(() => demandOf(widgets), [widgets]);
}
