// Graphs screen: every live reading is listed on the left with its current
// value. Clicking one opens a graph of it on the right (up to four), and
// dragging one onto a graph replaces what that graph shows.

const { listen } = window.__TAURI__.event;
import { registerSearch, rerunSearch } from "./search.js";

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

const sidebar = document.getElementById("graph-sidebar");
const resizer = document.getElementById("graph-resizer");
const readingList = document.getElementById("graph-readings");
const readingHint = document.getElementById("graph-readings-hint");
const graphArea = document.getElementById("graph-area");
const emptyState = document.getElementById("graph-empty");
const chartFont = { family: "Montserrat, Arial, sans-serif", size: 11 };

// Readings by upper-case name:
// { name, value, unit, row, valueLabel }
const readings = new Map();

// Open graphs, in the order they are shown:
// { reading, card, chart, startTime, lastLabel, parts }
const graphs = [];

// The backend already rounds each reading to the decimals its unit is worth
// (two for volts, three for ratios), so show them all.
function formatValue(value) {
  if (value === null || value === undefined || Number.isNaN(value)) return "";
  return Number(value).toLocaleString(undefined, { maximumFractionDigits: 3 });
}

function hexToRgba(hex, alpha) {
  const value = Number.parseInt(hex.slice(1), 16);
  return `rgba(${value >> 16}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`;
}

function graphOf(reading) {
  return graphs.find((graph) => graph.reading === reading);
}

// ---------------------------------------------------------------- readings

// The dashboard forwards every reading it shows. A reading joins the list
// the first time real data arrives for it, so everything listed can be
// graphed.
listen("update-graphs", (event) => {
  const name = event.payload.name?.trim().toUpperCase();
  if (!name) return;

  const unit = (event.payload.unit ?? "").toUpperCase();
  const hasData = unit !== "NO DATA";

  let reading = readings.get(name);
  if (!reading) {
    if (!hasData) return;
    reading = addReading(name);
  }

  reading.value = hasData ? event.payload.value : null;
  reading.unit = hasData ? unit : "";
  reading.valueLabel.textContent = hasData
    ? `${formatValue(reading.value)} ${reading.unit}`.trim()
    : "N/A";

  const graph = graphOf(reading);
  if (graph) showGraphValue(graph);
});

function addReading(name) {
  const row = document.createElement("li");
  row.className = "graph-reading";

  const nameLabel = document.createElement("span");
  nameLabel.className = "graph-reading-name";
  nameLabel.textContent = name;

  const valueLabel = document.createElement("span");
  valueLabel.className = "graph-reading-value";

  row.append(nameLabel, valueLabel);

  const reading = { name, value: null, unit: "", row, valueLabel };
  readings.set(name, reading);

  // Keep the list in alphabetical order.
  const next = Array.from(readingList.children).find(
    (other) => other.dataset.name > name,
  );
  row.dataset.name = name;
  readingList.insertBefore(row, next ?? null);

  row.addEventListener("pointerdown", (event) => startPress(event, reading));
  rerunSearch("graphs");
  showHint();
  return reading;
}

// The header's search box filters the list of readings.
registerSearch("graphs", {
  placeholder: "SEARCH LIVE DATA",
  apply: (query) => {
    let matches = 0;
    for (const reading of readings.values()) {
      const match = reading.name.includes(query);
      reading.row.style.display = match ? "" : "none";
      if (match) matches++;
    }
    return matches;
  },
});

function showHint(message) {
  if (message) {
    readingHint.textContent = message;
  } else if (readings.size === 0) {
    readingHint.textContent = "CONNECT TO A VEHICLE TO SEE ITS LIVE DATA";
  } else if (graphs.length >= MAX_GRAPHS) {
    readingHint.textContent = "DRAG A READING ONTO A GRAPH TO REPLACE IT";
  } else {
    readingHint.textContent = "CLICK A READING TO GRAPH IT";
  }
}

// ------------------------------------------------------------------ graphs

function createChart(canvas) {
  // What is being graphed and its unit are shown in the card's header, so
  // the chart itself only needs quiet axes and the line.
  const axis = {
    border: { display: false },
    grid: { color: "#1f1f1f", drawTicks: false },
    ticks: { color: "#615c68", font: chartFont, padding: 8 },
  };

  return new Chart(canvas.getContext("2d"), {
    type: "line",
    data: {
      labels: [],
      datasets: [
        {
          data: [],
          borderColor: GRAPH_COLOR,
          borderWidth: 2,
          tension: 0.3,
          // Shade between the line and the bottom of the chart. (Plain
          // `true` shades towards zero, which for readings below zero is
          // above the line.)
          fill: "start",
          // Fades from the line down to nothing.
          backgroundColor: (context) => {
            const area = context.chart.chartArea;
            if (!area) return "transparent";

            const gradient = context.chart.ctx.createLinearGradient(
              0,
              area.top,
              0,
              area.bottom,
            );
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
          ticks: {
            ...axis.ticks,
            autoSkip: true,
            maxTicksLimit: 6,
            maxRotation: 0,
          },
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

function createCard() {
  const card = document.createElement("div");
  card.className = "graph-card";

  const header = document.createElement("div");
  header.className = "graph-card-header";

  const title = document.createElement("div");
  title.className = "graph-card-title";

  const range = document.createElement("div");
  range.className = "graph-card-range";

  const readout = document.createElement("div");
  readout.className = "graph-readout";

  const value = document.createElement("span");
  value.className = "graph-value";

  const unit = document.createElement("span");
  unit.className = "graph-unit";

  const close = document.createElement("button");
  close.className = "graph-card-close";
  close.title = "Close this graph";
  close.textContent = "×";

  const body = document.createElement("div");
  body.className = "graph-card-body";

  const canvas = document.createElement("canvas");

  readout.append(value, unit);
  header.append(title, range, readout, close);
  body.appendChild(canvas);
  card.append(header, body);

  return { card, title, range, value, unit, close, canvas };
}

function showGraphValue(graph) {
  const { reading, parts } = graph;
  parts.value.textContent =
    reading.value === null ? "N/A" : formatValue(reading.value);
  parts.unit.textContent = reading.unit;
}

// Points a graph at a reading and starts its history again from empty.
function showReading(graph, reading) {
  if (graph.reading) graph.reading.row.classList.remove("graphed");

  graph.reading = reading;
  graph.startTime = Date.now();
  graph.lastLabel = null;
  graph.parts.title.textContent = reading.name;
  graph.parts.range.textContent = "";
  graph.chart.data.labels = [];
  graph.chart.data.datasets[0].data = [];
  graph.chart.update();

  reading.row.classList.add("graphed");
  showGraphValue(graph);
}

function openGraph(reading) {
  if (graphs.length >= MAX_GRAPHS) return false;

  const parts = createCard();
  graphArea.appendChild(parts.card);

  const graph = {
    reading: null,
    card: parts.card,
    chart: createChart(parts.canvas),
    startTime: 0,
    lastLabel: null,
    parts,
  };
  graphs.push(graph);
  parts.close.addEventListener("click", () => closeGraph(graph));

  showReading(graph, reading);
  showLayout();
  return true;
}

function closeGraph(graph) {
  graph.reading.row.classList.remove("graphed");
  graph.chart.destroy();
  graph.card.remove();
  graphs.splice(graphs.indexOf(graph), 1);
  showLayout();
}

// Puts `reading` on `graph`. A reading is only ever on one graph, so if it
// was already open elsewhere the two graphs trade places.
function replaceGraph(graph, reading) {
  if (graph.reading === reading) return;

  const other = graphOf(reading);
  const previous = graph.reading;
  showReading(graph, reading);
  if (other) showReading(other, previous);
}

// The graph area arranges itself by how many graphs are open (see
// graphs.css): one fills it, two stack, three and four form a grid.
function showLayout() {
  graphArea.dataset.count = graphs.length;
  emptyState.style.display = graphs.length === 0 ? "" : "none";
  showHint();
}

// Once a second every open graph takes its reading's latest value.
setInterval(() => {
  for (const graph of graphs) {
    const elapsedMs = Date.now() - graph.startTime;
    const minutes = Math.floor(elapsedMs / 60000);
    const seconds = Math.floor((elapsedMs % 60000) / 1000);
    const label = `${minutes}:${seconds.toString().padStart(2, "0")}`;

    if (label === graph.lastLabel || graph.reading.value === null) continue;
    graph.lastLabel = label;

    const { labels, datasets } = graph.chart.data;
    const data = datasets[0].data;
    if (labels.length >= HISTORY) {
      labels.shift();
      data.shift();
    }
    labels.push(label);
    data.push(graph.reading.value);
    graph.chart.update();

    graph.parts.range.textContent =
      `LOW ${formatValue(Math.min(...data))} · HIGH ${formatValue(Math.max(...data))}`;
  }
}, 1000);

// ---------------------------------------------------------- click and drag

// A press on a reading is a click (open or close its graph) unless the
// pointer moves, in which case the reading is being dragged to a graph.
function startPress(pressEvent, reading) {
  if (pressEvent.button !== 0) return;
  pressEvent.preventDefault();

  let chip = null;
  let target = null;

  const cardAt = (x, y) =>
    document.elementFromPoint(x, y)?.closest(".graph-card") ?? null;

  const setTarget = (card) => {
    if (target === card) return;
    target?.classList.remove("drop-target");
    target = card;
    target?.classList.add("drop-target");
  };

  const onMove = (moveEvent) => {
    const distance = Math.hypot(
      moveEvent.clientX - pressEvent.clientX,
      moveEvent.clientY - pressEvent.clientY,
    );

    if (!chip) {
      if (distance < DRAG_THRESHOLD) return;

      chip = document.createElement("div");
      chip.className = "graph-drag-chip";
      chip.textContent = reading.name;
      document.body.appendChild(chip);
      reading.row.classList.add("dragging");
      graphArea.classList.add("dragging");
    }

    chip.style.left = `${moveEvent.clientX + 12}px`;
    chip.style.top = `${moveEvent.clientY + 12}px`;

    // The chip follows the pointer, so look underneath it.
    chip.style.display = "none";
    setTarget(cardAt(moveEvent.clientX, moveEvent.clientY));
    chip.style.display = "";
  };

  const onRelease = (releaseEvent) => {
    document.removeEventListener("pointermove", onMove);
    document.removeEventListener("pointerup", onRelease);
    document.removeEventListener("pointercancel", onRelease);

    if (!chip) {
      if (releaseEvent.type === "pointerup") toggleReading(reading);
      return;
    }

    chip.remove();
    reading.row.classList.remove("dragging");
    graphArea.classList.remove("dragging");

    const card = target;
    setTarget(null);
    if (releaseEvent.type !== "pointerup") return;

    const overArea = document
      .elementFromPoint(releaseEvent.clientX, releaseEvent.clientY)
      ?.closest("#graph-area");

    if (card) {
      replaceGraph(
        graphs.find((graph) => graph.card === card),
        reading,
      );
    } else if (overArea && !graphOf(reading)) {
      // Dropped on empty space: open it as a new graph if there is room.
      if (!openGraph(reading)) showHint("FOUR GRAPHS ARE OPEN. DROP IT ON ONE TO REPLACE IT");
    }
  };

  document.addEventListener("pointermove", onMove);
  document.addEventListener("pointerup", onRelease);
  document.addEventListener("pointercancel", onRelease);
}

function toggleReading(reading) {
  const graph = graphOf(reading);
  if (graph) {
    closeGraph(graph);
  } else if (!openGraph(reading)) {
    showHint("FOUR GRAPHS ARE OPEN. CLOSE ONE, OR DRAG THIS ONTO ONE");
  }
}

// ------------------------------------------------------------ list width

function setListWidth(width) {
  const clamped = Math.min(LIST_MAX_WIDTH, Math.max(LIST_MIN_WIDTH, width));
  sidebar.style.flexBasis = `${clamped}px`;
  return clamped;
}

try {
  const saved = Number.parseInt(localStorage.getItem(LIST_WIDTH_KEY), 10);
  if (Number.isFinite(saved)) setListWidth(saved);
} catch {
  // Storage unavailable; the default width is fine.
}

// Dragging the strip between the list and the graphs resizes the list.
resizer.addEventListener("pointerdown", (pressEvent) => {
  if (pressEvent.button !== 0) return;
  pressEvent.preventDefault();

  const startWidth = sidebar.getBoundingClientRect().width;
  let width = startWidth;
  resizer.classList.add("resizing");

  const onMove = (moveEvent) => {
    width = setListWidth(startWidth + moveEvent.clientX - pressEvent.clientX);
  };

  const onRelease = () => {
    document.removeEventListener("pointermove", onMove);
    document.removeEventListener("pointerup", onRelease);
    document.removeEventListener("pointercancel", onRelease);
    resizer.classList.remove("resizing");

    try {
      localStorage.setItem(LIST_WIDTH_KEY, String(Math.round(width)));
    } catch {
      // Not being able to remember the width is harmless.
    }
  };

  document.addEventListener("pointermove", onMove);
  document.addEventListener("pointerup", onRelease);
  document.addEventListener("pointercancel", onRelease);
});

// Double-clicking the strip puts the list back to its default width.
resizer.addEventListener("dblclick", () => {
  sidebar.style.flexBasis = "";
  try {
    localStorage.removeItem(LIST_WIDTH_KEY);
  } catch {
    // Nothing to forget.
  }
});

showLayout();
