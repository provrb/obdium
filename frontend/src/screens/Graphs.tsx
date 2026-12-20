// Graphs screen: every live reading is listed on the left with its current
// value. Clicking one opens a graph of it on the right (up to four), and
// dragging one onto a graph replaces what that graph shows.

import {
  CategoryScale,
  Chart,
  Filler,
  LinearScale,
  LineController,
  LineElement,
  PointElement,
  Tooltip,
  type ScriptableContext,
} from "chart.js";
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { useDragBack } from "../../prototype/space/dragBack";
import { perSecond, WINDOW_OPTIONS } from "../../prototype/space/graph";
import { markers, momentText } from "../../prototype/space/markers";
import { isRecorded, latest, longestGap, now, samplesOf, seriesKey, unitOf, useTelemetry, valueThen, view } from "../../prototype/space/telemetry";
import { Select } from "../components/Select";
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import { tokenColour } from "../lib/themes";
import { onScreen } from "../state/demand";
import { graphReadings, type Reading } from "../state/readings";
import { settings } from "../state/settings";
import { reportMatches, useSearchQuery } from "../state/ui";
import { Screen } from "./Screen";

Chart.register(LineController, LineElement, PointElement, LinearScale, CategoryScale, Filler, Tooltip);

const MAX_GRAPHS = 4;

// How far the pointer must move before a press on a reading becomes a drag
// instead of a click.
const DRAG_THRESHOLD = 6;

// The reading list can be dragged wider or narrower, within these limits.
const LIST_WIDTH_KEY = "graphListWidth";
const LIST_MIN_WIDTH = 200;
const LIST_MAX_WIDTH = 520;

const chartFont = { family: "Montserrat, Arial, sans-serif", size: 11 };

// The backend already rounds each reading to the decimals its unit is worth
// (two for volts, three for ratios), so show them all.
function formatValue(value: number | null | undefined) {
  if (value === null || value === undefined || Number.isNaN(value)) return "";
  return Number(value).toLocaleString(undefined, { maximumFractionDigits: 3 });
}

/** Its value at the moment being looked at. A recording moves them itself. */
const valueNow = (reading: Reading) => (view.get().at === null || isRecorded() ? reading.value : valueThen(seriesKey(reading.name)));

function hexToRgba(hex: string, alpha: number) {
  const value = Number.parseInt(hex.slice(1), 16);
  return `rgba(${value >> 16}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`;
}

interface OpenGraph {
  id: number;
  /** Upper-case reading name. */
  reading: string;
  /** How much it shows, in seconds. */
  window: number;
}

let nextGraphId = 1;

function savedListWidth(): number | null {
  try {
    const saved = Number.parseInt(localStorage.getItem(LIST_WIDTH_KEY) ?? "", 10);
    if (Number.isFinite(saved)) return clampWidth(saved);
  } catch {
    // Storage unavailable; the default width is fine.
  }
  return null;
}

const clampWidth = (width: number) => Math.min(LIST_MAX_WIDTH, Math.max(LIST_MIN_WIDTH, width));

export function Graphs() {
  const readings = useStore(graphReadings, (s) => s.readings);
  useStore(view, (s) => s.at);
  const [graphs, setGraphs] = useState<OpenGraph[]>([]);
  const [hintOverride, setHintOverride] = useState<string | null>(null);
  const [listWidth, setListWidth] = useState<number | null>(savedListWidth);
  const [dragging, setDragging] = useState<string | null>(null);
  const [resizing, setResizing] = useState(false);
  const graphsRef = useRef(graphs);
  graphsRef.current = graphs;
  const sidebar = useRef<HTMLDivElement>(null);
  const query = useSearchQuery("graphs");
  const theme = useStore(settings, (s) => s.values.theme);

  // Keep the list in alphabetical order.
  const list = [...readings.values()].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  const matches = list.filter((reading) => reading.name.includes(query)).length;
  useEffect(() => reportMatches("graphs", matches), [matches, query]);

  // Any change to what is listed or open puts the usual hint back.
  useEffect(() => setHintOverride(null), [graphs.length, readings.size]);

  let hint: string;
  if (hintOverride) hint = hintOverride;
  else if (readings.size === 0) hint = "Connect to your car to see live data";
  else if (graphs.length >= MAX_GRAPHS) hint = "Drag a reading onto a graph to replace it";
  else hint = "Click a reading to graph it";

  const graphedSources = graphs.map((graph) => readings.get(graph.reading)?.source ?? "").filter(Boolean).join("\n");
  useEffect(() => onScreen.set({ graphs: graphedSources ? graphedSources.split("\n") : [] }), [graphedSources]);

  const graphOf = (name: string) => graphsRef.current.find((graph) => graph.reading === name);

  const openGraph = (name: string) => {
    if (graphsRef.current.length >= MAX_GRAPHS) return false;
    const next = [...graphsRef.current, { id: nextGraphId++, reading: name, window: 60 }];
    graphsRef.current = next;
    setGraphs(next);
    return true;
  };

  const closeGraph = (id: number) => {
    const next = graphsRef.current.filter((graph) => graph.id !== id);
    graphsRef.current = next;
    setGraphs(next);
  };

  // Puts `name` on the graph `id`. A reading is only ever on one graph, so
  // if it was already open elsewhere the two graphs trade places.
  const replaceGraph = (id: number, name: string) => {
    const target = graphsRef.current.find((graph) => graph.id === id);
    if (!target || target.reading === name) return;
    const other = graphOf(name);
    const previous = target.reading;
    const next = graphsRef.current.map((graph) => {
      if (graph.id === id) return { ...graph, reading: name };
      if (other && graph.id === other.id) return { ...graph, reading: previous };
      return graph;
    });
    graphsRef.current = next;
    setGraphs(next);
  };

  const setWindow = (id: number, window: number) => {
    const next = graphsRef.current.map((graph) => (graph.id === id ? { ...graph, window } : graph));
    graphsRef.current = next;
    setGraphs(next);
  };

  const toggleReading = (name: string) => {
    const graph = graphOf(name);
    if (graph) closeGraph(graph.id);
    else if (!openGraph(name)) setHintOverride("Four graphs is the limit. Close one, or drag this onto one");
  };

  // A press on a reading is a click (open or close its graph) unless the
  // pointer moves, in which case the reading is being dragged to a graph.
  const startPress = (pressEvent: ReactPointerEvent, name: string) => {
    if (pressEvent.button !== 0) return;
    pressEvent.preventDefault();
    const startX = pressEvent.clientX;
    const startY = pressEvent.clientY;

    let chip: HTMLDivElement | null = null;
    let target: HTMLElement | null = null;

    const cardAt = (x: number, y: number) =>
      (document.elementFromPoint(x, y)?.closest(".graph-card") as HTMLElement | null) ?? null;

    const setTarget = (card: HTMLElement | null) => {
      if (target === card) return;
      target?.classList.remove("drop-target");
      target = card;
      target?.classList.add("drop-target");
    };

    const onMove = (moveEvent: PointerEvent) => {
      const distance = Math.hypot(moveEvent.clientX - startX, moveEvent.clientY - startY);

      if (!chip) {
        if (distance < DRAG_THRESHOLD) return;
        chip = document.createElement("div");
        chip.className = "graph-drag-chip";
        chip.textContent = name;
        document.body.appendChild(chip);
        setDragging(name);
      }

      chip.style.left = `${moveEvent.clientX + 12}px`;
      chip.style.top = `${moveEvent.clientY + 12}px`;

      // The chip follows the pointer, so look underneath it.
      chip.style.display = "none";
      setTarget(cardAt(moveEvent.clientX, moveEvent.clientY));
      chip.style.display = "";
    };

    const onRelease = (releaseEvent: PointerEvent) => {
      document.removeEventListener("pointermove", onMove);
      document.removeEventListener("pointerup", onRelease);
      document.removeEventListener("pointercancel", onRelease);

      if (!chip) {
        if (releaseEvent.type === "pointerup") toggleReading(name);
        return;
      }

      chip.remove();
      setDragging(null);

      const card = target;
      setTarget(null);
      if (releaseEvent.type !== "pointerup") return;

      const overArea = document.elementFromPoint(releaseEvent.clientX, releaseEvent.clientY)?.closest("#graph-area");

      if (card) {
        replaceGraph(Number(card.dataset.graphId), name);
      } else if (overArea && !graphOf(name)) {
        // Dropped on empty space: open it as a new graph if there is room.
        if (!openGraph(name)) setHintOverride("Four graphs are open. Drop it on one to replace it");
      }
    };

    document.addEventListener("pointermove", onMove);
    document.addEventListener("pointerup", onRelease);
    document.addEventListener("pointercancel", onRelease);
  };

  // Dragging the strip between the list and the graphs resizes the list.
  const startResize = (pressEvent: ReactPointerEvent) => {
    if (pressEvent.button !== 0 || !sidebar.current) return;
    pressEvent.preventDefault();

    const startWidth = sidebar.current.getBoundingClientRect().width;
    const startX = pressEvent.clientX;
    let width = startWidth;
    setResizing(true);

    const onMove = (moveEvent: PointerEvent) => {
      width = clampWidth(startWidth + moveEvent.clientX - startX);
      setListWidth(width);
    };

    const onRelease = () => {
      document.removeEventListener("pointermove", onMove);
      document.removeEventListener("pointerup", onRelease);
      document.removeEventListener("pointercancel", onRelease);
      setResizing(false);
      try {
        localStorage.setItem(LIST_WIDTH_KEY, String(Math.round(width)));
      } catch {
        // Not being able to remember the width is harmless.
      }
    };

    document.addEventListener("pointermove", onMove);
    document.addEventListener("pointerup", onRelease);
    document.addEventListener("pointercancel", onRelease);
  };

  const graphed = new Set(graphs.map((graph) => graph.reading));

  return (
    <Screen id="graphs">
      <div id="graphs-header" className="screen-label">
        Graphs
      </div>
      <div className="connection-details">Compare live readings over time</div>

      <div className="graphs">
        <div
          className="graph-sidebar"
          id="graph-sidebar"
          ref={sidebar}
          style={listWidth !== null ? { flexBasis: `${listWidth}px` } : undefined}
        >
          <div className="graph-readings-hint" id="graph-readings-hint">
            {hint}
          </div>
          <ul className="graph-readings fades" id="graph-readings" ref={scrollFade}>
            {list.map((reading) => {
              const value = valueNow(reading);
              const classes = ["graph-reading"];
              if (graphed.has(reading.name)) classes.push("graphed");
              if (dragging === reading.name) classes.push("dragging");
              return (
                <li
                  key={reading.name}
                  className={classes.join(" ")}
                  data-name={reading.name}
                  style={reading.name.includes(query) ? undefined : { display: "none" }}
                  onPointerDown={(event) => startPress(event, reading.name)}
                >
                  <span className="graph-reading-name">{reading.label}</span>
                  <span className="graph-reading-value">
                    {value === null ? "N/A" : `${formatValue(value)} ${reading.unitLabel}`.trim()}
                  </span>
                </li>
              );
            })}
          </ul>
        </div>

        <div
          className={resizing ? "graph-resizer resizing" : "graph-resizer"}
          id="graph-resizer"
          title="Drag to resize the list. Double-click to reset."
          onPointerDown={startResize}
          onDoubleClick={() => {
            // Back to the default width.
            setListWidth(null);
            try {
              localStorage.removeItem(LIST_WIDTH_KEY);
            } catch {
              // Nothing to forget.
            }
          }}
        ></div>

        {/* The graph area arranges itself by how many graphs are open (see
            graphs.css): one fills it, two stack, three and four form a grid. */}
        <div className={dragging ? "graph-area dragging" : "graph-area"} id="graph-area" data-count={graphs.length}>
          <div className="graph-empty" id="graph-empty" style={graphs.length === 0 ? undefined : { display: "none" }}>
            CLICK ANYTHING ON THE LEFT TO GRAPH IT.
            <br />
            FOUR AT A TIME, MAX.
          </div>
          {/* A chart keeps the colours it was made with, so a new theme makes new ones. */}
          {graphs.map((graph) => (
            <GraphCard key={`${graph.id} ${theme}`} graph={graph} reading={readings.get(graph.reading)} onWindow={(seconds) => setWindow(graph.id, seconds)} onClose={() => closeGraph(graph.id)} />
          ))}
        </div>
      </div>
    </Screen>
  );
}

/** Markers on a graph: which point each is at, and its note. */
type Marks = Map<number, string>;

function createChart(canvas: HTMLCanvasElement, marks: { current: Marks }) {
  // Every graph is drawn in the same colour.
  const graphColour = tokenColour("--graph");
  const markColour = tokenColour("--warn");
  const faint = tokenColour("--faint");

  // What is being graphed and its unit are shown in the card's header, so
  // the chart itself only needs quiet axes and the line.
  const axis = {
    border: { display: false },
    grid: { color: tokenColour("--raised-3"), drawTicks: false },
    ticks: { color: faint, font: chartFont, padding: 8 },
  };

  return new Chart(canvas.getContext("2d")!, {
    type: "line",
    plugins: [
      {
        id: "marks",
        afterDatasetsDraw({ ctx, chartArea, scales }) {
          ctx.save();
          ctx.strokeStyle = markColour;
          ctx.setLineDash([3, 3]);
          for (const index of marks.current.keys()) {
            const x = scales.x.getPixelForValue(index);
            ctx.beginPath();
            ctx.moveTo(x, chartArea.top);
            ctx.lineTo(x, chartArea.bottom);
            ctx.stroke();
          }
          ctx.restore();
        },
      },
    ],
    data: {
      labels: [] as string[],
      datasets: [
        {
          data: [] as (number | null)[],
          borderColor: graphColour,
          borderWidth: 2,
          tension: 0.3,
          // Shade between the line and the bottom of the chart. (Plain
          // `true` shades towards zero, which for readings below zero is
          // above the line.)
          fill: "start",
          // Fades from the line down to nothing.
          backgroundColor: (context: ScriptableContext<"line">) => {
            const area = context.chart.chartArea;
            if (!area) return "transparent";
            const gradient = context.chart.ctx.createLinearGradient(0, area.top, 0, area.bottom);
            gradient.addColorStop(0, hexToRgba(graphColour, 0.28));
            gradient.addColorStop(1, hexToRgba(graphColour, 0));
            return gradient;
          },
        },
      ],
    },
    options: {
      animation: false,
      responsive: true,
      maintainAspectRatio: false,
      interaction: { mode: "index", intersect: false },
      plugins: {
        legend: { display: false },
        title: { display: false },
        tooltip: {
          displayColors: false,
          backgroundColor: tokenColour("--panel"),
          borderColor: tokenColour("--line"),
          borderWidth: 1,
          titleColor: faint,
          bodyColor: tokenColour("--text"),
          titleFont: chartFont,
          bodyFont: { ...chartFont, size: 13, weight: "bold" },
          padding: 8,
          footerFont: chartFont,
          footerColor: markColour,
          callbacks: { footer: ([item]) => (item && marks.current.get(item.dataIndex)) || "" },
        },
      },
      scales: {
        x: {
          ...axis,
          grid: { display: false },
          ticks: { ...axis.ticks, autoSkip: true, maxTicksLimit: 6, maxRotation: 0 },
        },
        y: {
          ...axis,
          beginAtZero: true,
          ticks: { ...axis.ticks, maxTicksLimit: 5 },
        },
      },
      elements: {
        point: { radius: 0, hoverRadius: 4, hitRadius: 12 },
      },
    },
  });
}

function GraphCard({
  graph,
  reading,
  onWindow,
  onClose,
}: {
  graph: OpenGraph;
  reading: Reading | undefined;
  onWindow: (seconds: number) => void;
  onClose: () => void;
}) {
  const key = seriesKey(graph.reading);
  useTelemetry([key]);
  const marked = useStore(markers, (s) => s.list);
  const canvas = useRef<HTMLCanvasElement>(null);
  const chart = useRef<Chart<"line", (number | null)[], string> | null>(null);
  const marks = useRef<Marks>(new Map());
  const [range, setRange] = useState("");

  useEffect(() => {
    chart.current = createChart(canvas.current!, marks);
    return () => {
      chart.current?.destroy();
      chart.current = null;
    };
  }, []);

  // One point a second, on whole seconds, so a point keeps its place and its
  // label while the graph moves.
  const end = Math.floor(now() / 1000);
  useEffect(() => {
    const current = chart.current;
    if (!current) return;
    const points = perSecond(samplesOf(key), end, graph.window, longestGap(key));
    current.data.labels = points.map((point) => momentText(point.t));
    current.data.datasets[0].data = points.map((point) => point.v);
    marks.current = new Map();
    for (const marker of marked) {
      const index = Math.round((marker.t - points[0]?.t) / 1000);
      if (index >= 0 && index < points.length) marks.current.set(index, marker.note || "Marker");
    }
    current.update();
    const values = points.flatMap((point) => point.v ?? []);
    setRange(values.length ? `LOW ${formatValue(Math.min(...values))} · HIGH ${formatValue(Math.max(...values))}` : "");
  }, [key, end, graph.window, marked]);

  const drag = useDragBack(graph.window * 1000, range !== "");
  // The readings go when the connection does. Their history stays.
  const value = reading ? valueNow(reading) : latest(key);

  return (
    <div className="graph-card" data-graph-id={graph.id}>
      <div className="graph-card-header">
        <div className="graph-card-title">{graph.reading}</div>
        <div className="graph-card-range">{range}</div>
        <div className="graph-readout">
          <span className="graph-value">{value === null ? "N/A" : formatValue(value)}</span>
          <span className="graph-unit">{value === null ? "" : reading?.unit || unitOf(key).toUpperCase()}</span>
        </div>
        <Select
          className="wd-window"
          label="Graph history"
          options={WINDOW_OPTIONS(graph.window)}
          value={String(graph.window)}
          onChange={(seconds) => onWindow(Number(seconds))}
        />
        <button className="graph-card-close" title="Close this graph" onClick={onClose}>
          ×
        </button>
      </div>
      <div className="graph-card-body wd-plot drags" {...drag}>
        <canvas ref={canvas}></canvas>
      </div>
    </div>
  );
}
