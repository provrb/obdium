// The widgets a Space is built from. Each reads the telemetry store, and
// each says why it has nothing to show instead of showing 0.

import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Select } from "../../src/components/Select";
import { scrollFade } from "../../src/lib/scrollFade";
import { useStore } from "../../src/lib/store";
import { connection, vehicle } from "../../src/state/connection";
import { codeTitle, dtcs, scan } from "../../src/state/dtcs";
import { inOrder, readiness, readTests, STATUS_TEXT, statusOf } from "../../src/state/readiness";
import { settings } from "../../src/state/settings";
import type { WidgetKind } from "../shell/library";
import { cars, carName, carTitle, vinText } from "../shell/cars";
import { pastLimit } from "./alerts";
import { markers, momentText } from "./markers";
import { player } from "./recordings";
import { useDragBack } from "./dragBack";
import { graphSpan, WINDOW_OPTIONS } from "./graph";
import type { Widget } from "./document";
import { formatValue, makerSources, recordedSources, sourceInfo, type SourceInfo } from "./sources";
import { openPage } from "../shell/nav";
import { pressureUnit, tirePressures, tireSources, WHEELS } from "./tires";
import {
  connectionText,
  describeState,
  engineRunning,
  explainState,
  isRecorded,
  latest,
  longestGap,
  now,
  resolve,
  samplesOf,
  stateOf,
  unitOf,
  useTelemetry,
  view,
  type SourceState,
} from "./telemetry";
import { shownRange } from "./units";

export const KIND_NAMES: Record<WidgetKind, string> = {
  value: "Value",
  graph: "Graph",
  gauge: "Gauge",
  bar: "Bar",
  list: "Readings list",
  status: "Status",
  codes: "Trouble codes",
  readiness: "Readiness",
  vehicle: "Vehicle",
  tires: "Tire pressure",
  notes: "Notes",
  unknown: "Widget",
};

/** Kinds whose reading is picked from the list. */
export const hasReading = (kind: WidgetKind) => ["value", "graph", "gauge", "bar", "list", "status"].includes(kind);

/** What a widget is called: its own title, or what it reads. */
export function widgetTitle(widget: Widget): string {
  if (widget.label) return widget.label;
  if (!hasReading(widget.kind) || widget.kind === "list") return KIND_NAMES[widget.kind];
  const pick = widget.kind === "graph" || widget.kind === "status" ? widget.bindings[0] : resolve(widget.bindings)?.id;
  const name = (pick && sourceInfo(pick)?.name) || KIND_NAMES[widget.kind];
  return widget.kind === "graph" && widget.bindings.length > 1 ? `${name} and ${widget.bindings.length - 1} more` : name;
}

export const SERIES_COLOURS = ["var(--blue)", "var(--warn)", "var(--good)", "var(--violet)"];

/** How old a reading is, once it stops being current. A live reading says
 *  nothing: that's the normal case, and the number moving already shows it. */
function Age({ state }: { state: SourceState }) {
  if (state.kind !== "stale") return null;
  return <span className="wd-age">{describeState(state).label}</span>;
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

function Head({ title, about, pid, children }: { title: string; about?: string; pid?: string; children?: React.ReactNode }) {
  return (
    <div className="wd-head">
      <span className="wd-title" title={about ? `${title}. ${about}.` : title}>
        {title}
      </span>
      {children}
      {pid && <span className="wd-pid">{pid}</span>}
    </div>
  );
}

/** " past" when an alert's limit is passed, to colour the number. */
function past(source: SourceInfo, value: number | null, unit: string) {
  const { open } = player.get();
  return value !== null && (open ? pastLimit(source, value, unit, open.carId) : pastLimit(source, value, unit)) ? " past" : "";
}

/** What isn't a reading isn't in a recording. */
const NOT_RECORDED: SourceState = { kind: "unsupported", why: "Recordings only hold live readings" };

const hasValue = (state: SourceState) => state.kind === "live" || state.kind === "stale";

// ----------------------------------------------------------------- Value

function ValueWidget({ widget }: { widget: Widget }) {
  useTelemetry(widget.bindings);
  const opened = useRef(performance.now());
  const pick = resolve(widget.bindings);
  if (!pick) return <Empty widget={widget} />;
  const source = sourceInfo(pick.id);
  if (!source) return <Empty widget={widget} />;
  const state = stateOf(pick.id);
  const value = latest(pick.id);

  // Lowest and highest since the Space was opened, or the recording began.
  const since = isRecorded() ? 0 : opened.current;
  let min = Infinity;
  let max = -Infinity;
  for (const sample of samplesOf(pick.id)) {
    if (sample.t < since || sample.v === null) continue;
    min = Math.min(min, sample.v);
    max = Math.max(max, sample.v);
  }

  return (
    <>
      <Head title={widget.label ?? source.name} pid={source.technical}>
        <Age state={state} />
      </Head>
      {hasValue(state) && value !== null ? (
        <div className={"wd-value" + (state.kind === "stale" ? " stale" : "") + past(source, value, unitOf(pick.id))}>
          <div className="wd-number">
            {formatValue(source, value, unitOf(pick.id), widget.precision)}
            <small>{unitOf(pick.id)}</small>
          </div>
          {widget.extremes !== false && !source.states && min <= max && (
            <div className="wd-minmax">
              <span>
                min <b>{formatValue(source, min, unitOf(pick.id), widget.precision)}</b>
              </span>
              <span>
                max <b>{formatValue(source, max, unitOf(pick.id), widget.precision)}</b>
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

/** Says when this car can't give the first choice and it shows another. */
function Foot({ source, fallback, candidates }: { source: string; fallback: boolean; candidates: string[] }) {
  const info = sourceInfo(source);
  const first = sourceInfo(candidates[0]);
  if (!fallback || !first) return null;
  return (
    <div className="wd-foot" title={`Your car doesn't support ${first.name.toLowerCase()}, so this shows ${info?.name.toLowerCase()}.`}>
      Instead of {first.name.toLowerCase()}
    </div>
  );
}

// ----------------------------------------------------------------- Gauge

// Half a circle, the number sitting inside it and the ends of the range under
// its two feet. All of it is drawn in the SVG, so it scales as one piece and
// the number can't run into the arc at any widget size.
const ARC_START = 180;
const ARC_SWEEP = 180;
const DIAL = { x: 100, y: 96, r: 86 };

function polar(cx: number, cy: number, r: number, degrees: number) {
  const a = (degrees * Math.PI) / 180;
  return [cx + r * Math.cos(a), cy + r * Math.sin(a)];
}

function arc(cx: number, cy: number, r: number, from: number, to: number) {
  const [x1, y1] = polar(cx, cy, r, from);
  const [x2, y2] = polar(cx, cy, r, to);
  return `M ${x1} ${y1} A ${r} ${r} 0 0 1 ${x2} ${y2}`;
}

function GaugeWidget({ widget }: { widget: Widget }) {
  useTelemetry(widget.bindings);
  const pick = resolve(widget.bindings);
  if (!pick) return <Empty widget={widget} />;
  const source = sourceInfo(pick.id);
  if (!source) return <Empty widget={widget} />;
  const state = stateOf(pick.id);
  const value = latest(pick.id);
  const [low, high] = shownRange(source, unitOf(pick.id), widget);
  const shown = hasValue(state) && value !== null;
  const share = shown ? Math.max(0, Math.min(1, (value - low) / (high - low))) : 0;
  const text = shown ? formatValue(source, value, unitOf(pick.id), widget.precision) : "";

  return (
    <>
      <Head title={widget.label ?? source.name} pid={source.technical}>
        <Age state={state} />
      </Head>
      <div className={"wd-gauge" + (state.kind === "stale" ? " stale" : "") + past(source, shown ? value : null, unitOf(pick.id))}>
        <svg viewBox="0 0 200 118" role="img" aria-label={shown ? `${text} ${unitOf(pick.id)}` : explainState(state)?.title}>
          <path d={arc(DIAL.x, DIAL.y, DIAL.r, ARC_START, ARC_START + ARC_SWEEP)} className="wd-gauge-track" />
          {shown && share > 0.001 && (
            <path d={arc(DIAL.x, DIAL.y, DIAL.r, ARC_START, ARC_START + ARC_SWEEP * share)} className="wd-gauge-fill" />
          )}
          {shown ? (
            <>
              {/* Longer numbers get smaller, to stay inside the arc. */}
              <text x={DIAL.x} y="75" className="wd-gauge-number" fontSize={Math.min(40, 205 / text.length)}>
                {text}
              </text>
              <text x={DIAL.x} y="97" className="wd-gauge-unit">
                {unitOf(pick.id)}
              </text>
            </>
          ) : (
            <text x={DIAL.x} y="84" className="wd-gauge-unit">
              {explainState(state)?.title}
            </text>
          )}
          <text x={DIAL.x - DIAL.r} y="114" className="wd-gauge-end">
            {low.toLocaleString()}
          </text>
          <text x={DIAL.x + DIAL.r} y="114" className="wd-gauge-end">
            {high.toLocaleString()}
          </text>
        </svg>
      </div>
      <Foot source={pick.id} fallback={pick.fallback} candidates={widget.bindings} />
    </>
  );
}

// ------------------------------------------------------------------- Bar

function BarWidget({ widget }: { widget: Widget }) {
  useTelemetry(widget.bindings);
  const pick = resolve(widget.bindings);
  const source = pick && sourceInfo(pick.id);
  if (!pick || !source) return <Empty widget={widget} />;
  const state = stateOf(pick.id);
  const value = latest(pick.id);
  const unit = unitOf(pick.id);
  const [low, high] = shownRange(source, unit, widget);
  const share = (at: number) => Math.max(0, Math.min(1, (at - low) / (high - low)));
  // A range with zero inside it, like a fuel trim, fills from zero.
  const zero = share(0);
  const end = value === null ? zero : share(value);

  return (
    <>
      <Head title={widget.label ?? source.name} pid={source.technical}>
        <Age state={state} />
      </Head>
      {hasValue(state) && value !== null ? (
        <div className={"wd-bar" + (state.kind === "stale" ? " stale" : "") + past(source, value, unit)}>
          <div className="wd-number">
            {formatValue(source, value, unitOf(pick.id), widget.precision)}
            <small>{unit}</small>
            {/* Where the ends go when there's no room under the scale. */}
            <span className="wd-bar-span" aria-hidden="true">
              {low.toLocaleString()} to {high.toLocaleString()}
            </span>
          </div>
          <div className="wd-bar-track" aria-hidden="true">
            <i style={{ left: `${Math.min(zero, end) * 100}%`, width: `${Math.abs(end - zero) * 100}%` }} />
          </div>
          <div className="wd-bar-ends" aria-hidden="true">
            <span>{low.toLocaleString()}</span>
            <span>{high.toLocaleString()}</span>
          </div>
        </div>
      ) : (
        <Why state={state} />
      )}
      <Foot source={pick.id} fallback={pick.fallback} candidates={widget.bindings} />
    </>
  );
}

// --------------------------------------------------------- Readings list

function ListWidget({ widget }: { widget: Widget }) {
  useTelemetry(widget.bindings);
  if (widget.bindings.length === 0) return <Empty widget={widget} />;
  const states = widget.bindings.map(stateOf);
  // Said once when it's the same for every row.
  const why = ["disconnected", "needs-vehicle"].includes(states[0].kind) && states.every((state) => state.kind === states[0].kind) ? states[0] : null;
  return (
    <>
      <Head title={widgetTitle(widget)} />
      {why ? (
        <Why state={why} />
      ) : (
        <div className="wd-rows fades" ref={scrollFade}>
          {widget.bindings.map((id, i) => {
            const source = sourceInfo(id);
            const value = latest(id);
            const shown = source && hasValue(states[i]) && value !== null;
            return (
              <div key={id} className="wd-row" title={source?.technical}>
                <span>{source?.name ?? id}</span>
                {shown ? (
                  <b className={((states[i].kind === "stale" ? "stale" : "") + past(source, value, unitOf(id))).trim() || undefined} title={states[i].kind === "stale" ? describeState(states[i]).label : undefined}>
                    {formatValue(source, value, unitOf(id))}
                    {!source.states && <small>{unitOf(id)}</small>}
                  </b>
                ) : (
                  <em>{describeState(states[i]).label}</em>
                )}
              </div>
            );
          })}
        </div>
      )}
    </>
  );
}

// ----------------------------------------------------------------- Graph

function GraphWidget({ widget, onWindow, still }: { widget: Widget; onWindow?: (seconds: number) => void; still?: boolean }) {
  useTelemetry(widget.bindings);
  const marked = useStore(markers, (s) => s.list);
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 300, h: 120 });
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => setSize({ w: entry.contentRect.width, h: entry.contentRect.height }));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const requested = (widget.window ?? 60) * 1000;
  const at = now();
  const ids = widget.bindings.slice(0, 4);
  const span = graphSpan(at, requested, ids.map(samplesOf));
  const units = new Set(ids.map((id) => unitOf(id)));
  const shared = units.size === 1;

  // One range for all series when they share a unit, so two voltages are
  // comparable; otherwise each series uses its own.
  const ranges = ids.map((id) => {
    let low = Infinity;
    let high = -Infinity;
    for (const s of samplesOf(id)) {
      if (s.v === null || s.t < at - span) continue;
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
    const gapAfter = longestGap(id);
    const paths: string[] = [];
    let current = "";
    let previous: number | null = null;
    for (const s of samplesOf(id)) {
      if (s.t < at - span - 2000) continue;
      // A missing value, or too long since the last one: lift the pen.
      if (s.v === null || (previous !== null && s.t - previous > gapAfter)) {
        if (current) paths.push(current);
        current = "";
      }
      previous = s.t;
      if (s.v === null || !isFinite(low)) continue;
      const x = ((s.t - (at - span)) / span) * size.w;
      const y = size.h - ((s.v - low) / (high - low || 1)) * size.h;
      const point = `${x.toFixed(1)} ${y.toFixed(1)}`;
      current += current ? `L${point}` : `M${point}l0 0`;
    }
    if (current) paths.push(current);
    return { id, d: paths.join(" "), colour: SERIES_COLOURS[i] };
  });

  const drag = useDragBack(span, !still && lines.some((line) => line.d));
  const axis = shared ? pad(sharedRange) : null;
  const firstInfo = sourceInfo(ids[0]);
  const states = ids.map((id) => stateOf(id));
  const anyData = lines.some((line) => line.d);
  const why = states.every((s) => !hasValue(s)) ? states[0] : null;
  // The lines in words: each reading and where it is now.
  const spoken = ids
    .map((id, i) => {
      const info = sourceInfo(id);
      const value = latest(id);
      return `${info?.name ?? id}: ${info && hasValue(states[i]) && value !== null ? `${formatValue(info, value, unitOf(id))} ${unitOf(id)}` : describeState(states[i]).label}`;
    })
    .join(", ");

  return (
    <>
      <Head title={widgetTitle(widget)}>
        <Select
          className="wd-window"
          label="Graph history"
          options={WINDOW_OPTIONS(widget.window ?? 60)}
          value={String(widget.window ?? 60)}
          disabled={!onWindow}
          onChange={(value) => onWindow?.(Number(value))}
        />
      </Head>
      <div className={"wd-plot" + (still ? "" : " drags")} ref={box} {...drag}>
        <svg width={size.w} height={size.h} role="img" aria-label={spoken}>
          {[0.25, 0.5, 0.75].map((f) => (
            <line key={f} x1="0" x2={size.w} y1={size.h * f} y2={size.h * f} className="wd-grid" />
          ))}
          {marked
            .filter((marker) => marker.t > at - span && marker.t <= at)
            .map((marker) => {
              const x = ((marker.t - (at - span)) / span) * size.w;
              return (
                <g key={marker.id} className="wd-mark">
                  <line x1={x} x2={x} y1="0" y2={size.h} />
                  {/* Room to point at it. */}
                  <rect x={x - 5} y="0" width="10" height={size.h}>
                    <title>{momentText(marker.t) + (marker.note && `: ${marker.note}`)}</title>
                  </rect>
                </g>
              );
            })}
          {lines.map((line) => (
            <path key={line.id} d={line.d} stroke={line.colour} className="wd-line" />
          ))}
        </svg>
        {anyData && (
          <span className="wd-duration">
            {view.get().at !== null ? `${momentText(at - span)} to ${momentText(at)}` : span < requested ? `${Math.floor(span / 1000)} s so far` : `−${span / 1000} s`}
          </span>
        )}
        {axis && isFinite(axis[0]) && firstInfo && (
          <div className="wd-axis">
            <span>{formatValue(firstInfo, axis[1], unitOf(ids[0]))}</span>
            <span>{formatValue(firstInfo, axis[0], unitOf(ids[0]))}</span>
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
              <b>{hasValue(state) && value !== null && info ? `${formatValue(info, value, unitOf(id))} ${unitOf(id)}` : describeState(state).label}</b>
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
  if (!source) return <Empty widget={widget} />;
  let text: string;
  let state: SourceState | null = null;
  // Plain words. Only a problem gets a colour.
  let tone = "";
  if (id === "vehicle.engine_running") {
    state = stateOf(id);
    const running = engineRunning();
    text = running === null ? describeState(state).label : running ? "Running" : "Off";
    if (running === null) tone = "quiet";
  } else {
    text = connectionText();
    if (text === "Adapter only") tone = "warn";
    else if (!["Connected", "Demo mode", "Playing a recording"].includes(text)) tone = "quiet";
  }
  return (
    <>
      <Head title={widgetTitle(widget)} about={source?.technical}>
        {state && <Age state={state} />}
      </Head>
      <div className={`wd-status ${tone}`}>{text}</div>
    </>
  );
}

// ----------------------------------------------------------------- Notes

function NotesWidget({ widget, onText }: { widget: Widget; onText?: (text: string) => void }) {
  const [draft, setDraft] = useState(widget.text ?? "");
  useEffect(() => setDraft(widget.text ?? ""), [widget.text]);
  return (
    <>
      <Head title={widgetTitle(widget)}>
        <span
          className="wd-tag"
          title={widget.shared ? "Goes with the Space when you export it" : "Left out when you export this Space, unless you say otherwise"}
        >
          {widget.shared ? "Shared" : "Private"}
        </span>
      </Head>
      {onText ? (
        <textarea
          className="wd-notes"
          aria-label={widgetTitle(widget)}
          value={draft}
          maxLength={20000}
          placeholder="What are you checking? What'd you find?"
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
  const playing = useStore(player, (p) => p.open !== null);
  const state: SourceState = playing ? NOT_RECORDED : !link.connected ? { kind: "disconnected" } : link.vehicleQuiet ? { kind: "needs-vehicle" } : { kind: "live" };
  return (
    <>
      <Head title={widgetTitle(widget)}>
        {/* Reading codes only. A Space never clears them. */}
        <button className="wd-window" disabled={state.kind !== "live" || s.scanning} onClick={scan}>
          {s.scanning ? "Scanning…" : s.scanned ? "Scan again" : "Scan"}
        </button>
      </Head>
      {/* The codes of the last scan stay after disconnecting. */}
      {state.kind !== "live" && (playing || !s.scanned) ? (
        <Why state={state} />
      ) : !s.scanned ? (
        <div className="wd-why">
          <b>Not scanned yet</b>
          <span>Hit Scan to see if your car has any codes.</span>
        </div>
      ) : s.codes.length === 0 ? (
        <div className="wd-why">
          <b>No trouble codes</b>
          <span>Nothing came up on the last scan.</span>
        </div>
      ) : (
        <div className="wd-codes fades" ref={scrollFade}>
          {s.codes.map((code) => (
            <div key={code.name + code.status} className="wd-code">
              <b>{code.name}</b>
              <span>{codeTitle(code)}</span>
              <em className={code.status.toLowerCase()}>{code.status.charAt(0) + code.status.slice(1).toLowerCase()}</em>
            </div>
          ))}
        </div>
      )}
    </>
  );
}

// ------------------------------------------------------------- Readiness

function ReadinessWidget({ widget }: { widget: Widget }) {
  const { tests, loading } = useStore(readiness, (s) => s);
  const link = useStore(connection, (c) => c);
  const playing = useStore(player, (p) => p.open !== null);
  const state: SourceState = playing ? NOT_RECORDED : !link.connected ? { kind: "disconnected" } : link.vehicleQuiet ? { kind: "needs-vehicle" } : { kind: "live" };
  // Only what this car has. The Readiness screen lists the rest.
  const has = inOrder(tests).filter((test) => test.available);
  const ready = has.filter((test) => test.complete).length;
  return (
    <>
      <Head title={widgetTitle(widget)}>
        <button className="wd-window" disabled={state.kind !== "live" || loading} onClick={readTests}>
          {loading ? "Refreshing…" : "Refresh"}
        </button>
      </Head>
      {state.kind !== "live" ? (
        <Why state={state} />
      ) : has.length === 0 ? (
        <div className="wd-why">
          <b>{tests.length ? "No monitors reported" : "Not read yet"}</b>
          <span>{tests.length ? "The car didn't list any emissions self-tests." : "Hit Refresh to see which self-tests have finished."}</span>
        </div>
      ) : (
        <>
          <div className="wd-sum">
            {ready} of {has.length} ready
          </div>
          <div className="wd-rows fades" ref={scrollFade}>
            {has.map((test) => (
              <div key={test.name} className="wd-row">
                <span>{test.name}</span>
                <em className={statusOf(test)}>{STATUS_TEXT[statusOf(test)]}</em>
              </div>
            ))}
          </div>
        </>
      )}
    </>
  );
}

// --------------------------------------------------------------- Vehicle

/** Which car this is. It comes from the connection, so a shared Space shows
 *  the other person's car, never the one it was made on. */
function VehicleWidget({ widget }: { widget: Widget }) {
  const details = useStore(vehicle, (s) => s.details);
  const connected = useStore(connection, (s) => s.connected);
  const partial = useStore(settings, (s) => s.values.showPartialVin);
  const own = useStore(cars, (s) => s.list.find((car) => car.id === s.current));
  const played = useStore(player, (s) => s.open);
  return (
    <>
      <Head title={widgetTitle(widget)} />
      {played ? (
        <div className="wd-car">
          <b>{played.car?.make ? carName(played.car) : "Unknown vehicle"}</b>
        </div>
      ) : !connected ? (
        <Why state={{ kind: "disconnected" }} />
      ) : (
        <div className="wd-car">
          <b>{own ? carTitle(own) : details ? carName(details) : "Not read yet"}</b>
          {widget.vin !== false && details?.vin && <span>{vinText(details.vin, partial)}</span>}
        </div>
      )}
    </>
  );
}

// ---------------------------------------------------------------- Tires

const WHEEL_PLACES = { fl: { x: 56, y: 50 }, fr: { x: 164, y: 50 }, rl: { x: 56, y: 164 }, rr: { x: 164, y: 164 } };

const carTires = () => tireSources(isRecorded() ? recordedSources() : makerSources.get().offered);

/** Four circles where the wheels are. It finds the readings itself, so a
 *  shared Space works on another car. */
function TiresWidget({ widget }: { widget: Widget }) {
  const { all, offered } = useStore(makerSources, (s) => s);
  const link = useStore(connection, (c) => c);
  const preferred = useStore(settings, (s) => pressureUnit(s.values.unitPreferences.pressure));
  const playing = useStore(player, (p) => p.open !== null);
  const found = carTires();
  const ids = WHEELS.flatMap(({ key }) => found.wheels[key]?.id ?? []);
  useTelemetry(ids);
  const title = widgetTitle(widget);

  const down: SourceState | null = playing ? null : !link.connected ? { kind: "disconnected" } : link.vehicleQuiet ? { kind: "needs-vehicle" } : null;
  if (down)
    return (
      <>
        <Head title={title} />
        <Why state={down} />
      </>
    );
  if (ids.length === 0) {
    const listed = !playing && tireSources(all).any && !tireSources(offered).any;
    return (
      <>
        <Head title={title} />
        <div className="wd-why">
          <b>{playing ? "Not recorded" : listed ? "Not checked yet" : found.any ? "Wheels not named" : "Not available"}</b>
          <span>
            {playing
              ? "Tire pressure isn't in this recording."
              : listed
                ? "Check which manufacturer PIDs your car answers."
                : found.any
                  ? "Your car numbers its tire sensors without saying which wheel each is on. Use a Readings list."
                  : "OBDium has no tire pressure readings for this car."}
          </span>
          {listed && (
            <button className="btn wd-go" onClick={() => openPage("maker-readings")}>
              Manufacturer PIDs
            </button>
          )}
        </div>
      </>
    );
  }

  const values = tirePressures(
    WHEELS.map(({ key }) => {
      const source = found.wheels[key];
      return source && hasValue(stateOf(source.id)) ? { value: latest(source.id), unit: unitOf(source.id) } : null;
    }),
    preferred,
  );
  return (
    <>
      <Head title={title} />
      <div className="wd-tires">
        <svg viewBox="0 0 220 226">
          {WHEELS.map(({ key, name }, i) => {
            const { x, y } = WHEEL_PLACES[key];
            const source = found.wheels[key];
            const state = source && stateOf(source.id);
            const shown = values[i];
            const raw = source ? latest(source.id) : null;
            const why = !state ? "Not available" : hasValue(state) ? "No data" : describeState(state).label;
            const tone = (state?.kind === "stale" ? " stale" : "") + (source && shown ? past(source, raw, unitOf(source.id)) : "");
            return (
              <g key={key} className={"wd-tire" + tone} role="img" aria-label={`${name}: ${shown ? `${shown} ${preferred}` : why}`}>
                <title>{source ? `${source.name}${state?.kind === "stale" ? `, ${describeState(state).label}` : ""}` : `${name}: not available`}</title>
                <circle cx={x} cy={y} r="43" />
                {shown ? (
                  <>
                    <text x={x} y={y + 7} className="wd-tire-number">
                      {shown}
                    </text>
                    <text x={x} y={y + 23} className="wd-tire-unit">
                      {preferred}
                    </text>
                  </>
                ) : (
                  <text x={x} y={y + 4} className="wd-tire-unit">
                    {why}
                  </text>
                )}
                <text x={x} y={y + 58} className="wd-tire-name">
                  {name}
                </text>
              </g>
            );
          })}
        </svg>
      </div>
    </>
  );
}

function Empty({ widget }: { widget: Widget }) {
  return (
    <>
      <Head title={widgetTitle(widget)} />
      <div className="wd-why">
        <b>{widget.bindings.length ? "Unsupported reading" : "No reading chosen"}</b>
        <span>Edit the Space to pick one.</span>
      </div>
    </>
  );
}

export function WidgetBody({
  widget,
  onWindow,
  onText,
  still,
}: {
  widget: Widget;
  /** Being edited: dragging moves the widget, not the graph. */
  still?: boolean;
  onWindow?: (seconds: number) => void;
  onText?: (text: string) => void;
}) {
  switch (widget.kind) {
    case "value":
      return <ValueWidget widget={widget} />;
    case "gauge":
      return <GaugeWidget widget={widget} />;
    case "bar":
      return <BarWidget widget={widget} />;
    case "list":
      return <ListWidget widget={widget} />;
    case "readiness":
      return <ReadinessWidget widget={widget} />;
    case "tires":
      return <TiresWidget widget={widget} />;
    case "vehicle":
      return <VehicleWidget widget={widget} />;
    case "graph":
      return <GraphWidget widget={widget} onWindow={onWindow} still={still} />;
    case "status":
      return <StatusWidget widget={widget} />;
    case "notes":
      return <NotesWidget widget={widget} onText={onText} />;
    case "codes":
      return <CodesWidget widget={widget} />;
    case "unknown":
      return (
        <>
          <Head title={widget.label ?? "Widget"} />
          <div className="wd-why">
            <b>Made by a newer OBDium</b>
            <span>A "{widget.raw?.kind}" widget. It's kept as it is; update OBDium to see it.</span>
          </div>
        </>
      );
  }
}

/** The readings a set of widgets needs: what the open Space asks the
 *  engine for. Shared readings are asked for once. */
export function demandOf(widgets: Widget[]) {
  const ids = new Set<string>();
  for (const widget of widgets) {
    if (widget.kind === "graph" || widget.kind === "list") widget.bindings.forEach((id) => ids.add(id));
    else if (widget.kind === "value" || widget.kind === "gauge" || widget.kind === "bar") {
      const pick = resolve(widget.bindings);
      if (pick) ids.add(pick.id);
    } else if (widget.kind === "tires") {
      const { wheels } = carTires();
      for (const { key } of WHEELS) if (wheels[key]) ids.add(wheels[key].id);
    } else if (widget.bindings[0] === "vehicle.engine_running") ids.add("obd.01.0C");
  }
  return [...ids].filter((id) => sourceInfo(id)?.kind === "number" && stateOf(id).kind !== "unsupported");
}

export function useDemand(widgets: Widget[]) {
  return useMemo(() => demandOf(widgets), [widgets]);
}
