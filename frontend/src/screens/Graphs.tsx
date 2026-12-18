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
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import { onScreen } from "../state/demand";
import { graphReadings, type Reading } from "../state/readings";
import { reportMatches, useSearchQuery } from "../state/ui";
import { Screen } from "./Screen";

Chart.register(LineController, LineElement, PointElement, LinearScale, CategoryScale, Filler, Tooltip);

const MAX_GRAPHS = 4;

// How many one-second samples a graph keeps: the last minute.
const HISTORY = 60;

// How far the pointer must move before a press on a reading becomes a drag
// instead of a click.
const DRAG_THRESHOLD = 6;

// Every graph is drawn in the same colour.
const GRAPH_COLOR = "#3b8ed6";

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

function hexToRgba(hex: string, alpha: number) {
  const value = Number.parseInt(hex.slice(1), 16);
  return `rgba(${value >> 16}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`;
}

interface OpenGraph {
  id: number;
  /** Upper-case reading name. */
  reading: string;
  /** Changes whenever the graph starts its history again. */
  startTime: number;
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
  const [graphs, setGraphs] = useState<OpenGraph[]>([]);
  const [hintOverride, setHintOverride] = useState<string | null>(null);
  const [listWidth, setListWidth] = useState<number | null>(savedListWidth);
  const [dragging, setDragging] = useState<string | null>(null);
  const [resizing, setResizing] = useState(false);
  const graphsRef = useRef(graphs);
  graphsRef.current = graphs;
  const sidebar = useRef<HTMLDivElement>(null);
  const query = useSearchQuery("graphs");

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
    const next = [...graphsRef.current, { id: nextGraphId++, reading: name, startTime: Date.now() }];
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
    const now = Date.now();
    const next = graphsRef.current.map((graph) => {
      if (graph.id === id) return { ...graph, reading: name, startTime: now };
      if (other && graph.id === other.id) return { ...graph, reading: previous, startTime: now };
      return graph;
    });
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
                    {reading.value === null ? "N/A" : `${formatValue(reading.value)} ${reading.unitLabel}`.trim()}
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
          {graphs.map((graph) => (
            <GraphCard key={graph.id} graph={graph} reading={readings.get(graph.reading)} onClose={() => closeGraph(graph.id)} />
          ))}
        </div>
      </div>
    </Screen>
  );
}

function createChart(canvas: HTMLCanvasElement) {
  // What is being graphed and its unit are shown in the card's header, so
  // the chart itself only needs quiet axes and the line.
  const axis = {
    border: { display: false },
    grid: { color: "#1f1f1f", drawTicks: false },
    ticks: { color: "#615c68", font: chartFont, padding: 8 },
  };

  return new Chart(canvas.getContext("2d")!, {
    type: "line",
    data: {
      labels: [] as string[],
      datasets: [
        {
          data: [] as number[],
          borderColor: GRAPH_COLOR,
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
            gradient.addColorStop(0, hexToRgba(GRAPH_COLOR, 0.28));
            gradient.addColorStop(1, hexToRgba(GRAPH_COLOR, 0));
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
          backgroundColor: "#0f0f0f",
          borderColor: "#262626",
          borderWidth: 1,
          titleColor: "#615c68",
          bodyColor: "#f7f3ff",
          titleFont: chartFont,
          bodyFont: { ...chartFont, size: 13, weight: "bold" },
          padding: 8,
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

function GraphCard({ graph, reading, onClose }: { graph: OpenGraph; reading: Reading | undefined; onClose: () => void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const chart = useRef<Chart<"line", number[], string> | null>(null);
  const latest = useRef(reading);
  latest.current = reading;
  const [range, setRange] = useState("");

  useEffect(() => {
    chart.current = createChart(canvas.current!);
    return () => {
      chart.current?.destroy();
      chart.current = null;
    };
  }, []);

  // A new reading on this graph starts its history again from empty, and
  // once a second the graph takes its reading's latest value.
  useEffect(() => {
    const current = chart.current;
    if (!current) return;
    current.data.labels = [];
    current.data.datasets[0].data = [];
    current.update();
    setRange("");

    let lastLabel: string | null = null;
    const timer = setInterval(() => {
      const value = latest.current?.value;
      const elapsedMs = Date.now() - graph.startTime;
      const minutes = Math.floor(elapsedMs / 60000);
      const seconds = Math.floor((elapsedMs % 60000) / 1000);
      const label = `${minutes}:${seconds.toString().padStart(2, "0")}`;

      if (label === lastLabel || value === null || value === undefined) return;
      lastLabel = label;

      const labels = current.data.labels as string[];
      const data = current.data.datasets[0].data;
      if (labels.length >= HISTORY) {
        labels.shift();
        data.shift();
      }
      labels.push(label);
      data.push(value);
      current.update();

      setRange(`LOW ${formatValue(Math.min(...data))} · HIGH ${formatValue(Math.max(...data))}`);
    }, 1000);
    return () => clearInterval(timer);
  }, [graph.reading, graph.startTime]);

  return (
    <div className="graph-card" data-graph-id={graph.id}>
      <div className="graph-card-header">
        <div className="graph-card-title">{graph.reading}</div>
        <div className="graph-card-range">{range}</div>
        <div className="graph-readout">
          <span className="graph-value">
            {reading?.value === null || reading === undefined ? "N/A" : formatValue(reading.value)}
          </span>
          <span className="graph-unit">{reading?.unit ?? ""}</span>
        </div>
        <button className="graph-card-close" title="Close this graph" onClick={onClose}>
          ×
        </button>
      </div>
      <div className="graph-card-body">
        <canvas ref={canvas}></canvas>
      </div>
    </div>
  );
}
