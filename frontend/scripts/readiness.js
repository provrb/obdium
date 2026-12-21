// I/M Readiness screen: which of the vehicle's emissions self-tests
// (monitors) have finished running.

const { listen, emit } = window.__TAURI__.event;
const { save } = window.__TAURI__.dialog;
const { writeFile } = window.__TAURI__.fs;
import { addNotification } from "./features.js";
import { registerSearch, rerunSearch } from "./search.js";

const summary = document.getElementById("readiness-summary");
const progress = document.getElementById("readiness-progress");
const progressFill = document.getElementById("readiness-progress-fill");
const list = document.getElementById("readiness-tests-list");
const emptyMessage = document.getElementById("readiness-empty");
const refreshButton = document.getElementById("readiness-test-refresh");
const exportButton = document.getElementById("readiness-test-export");

// Tests as last reported: { name, available, complete }
let tests = [];
let connectionActive = false;

const DEFAULT_EMPTY_MESSAGE = "CONNECT TO A VEHICLE FIRST, THEN REFRESH.";

function clearReadinessTests() {
  tests = [];
  emptyMessage.textContent = DEFAULT_EMPTY_MESSAGE;
  render();
}

// A monitor the vehicle has is either ready (its self-test has finished) or
// not ready yet. One it does not have is not supported.
function statusOf(test) {
  if (!test.available) return "unsupported";
  return test.complete ? "ready" : "not-ready";
}

const STATUS_LABELS = {
  ready: "READY",
  "not-ready": "NOT READY",
  unsupported: "NOT SUPPORTED",
};

function createRow(test) {
  const status = statusOf(test);

  const row = document.createElement("div");
  row.className = `readiness-row ${status}`;

  const name = document.createElement("span");
  name.className = "readiness-row-name";
  name.textContent = test.name.toUpperCase();

  const tag = document.createElement("span");
  tag.className = "readiness-row-tag";
  tag.textContent = STATUS_LABELS[status];

  row.append(name, tag);
  return row;
}

function render() {
  // What still needs to run comes first, then what is done, then the
  // monitors this vehicle does not have.
  const order = { "not-ready": 0, ready: 1, unsupported: 2 };
  const sorted = [...tests].sort((a, b) => order[statusOf(a)] - order[statusOf(b)]);
  list.replaceChildren(...sorted.map(createRow));
  rerunSearch("readiness-tests");

  const supported = tests.filter((test) => test.available);
  const ready = supported.filter((test) => test.complete).length;
  const waiting = supported.length - ready;

  exportButton.disabled = tests.length === 0;
  emptyMessage.style.display = tests.length === 0 ? "" : "none";
  progress.style.display = supported.length === 0 ? "none" : "";

  if (tests.length === 0) {
    progressFill.style.width = "0%";
    summary.textContent = "VIEW STATUS OF INSPECTION/MAINTENANCE TESTS";
    return;
  }

  if (supported.length === 0) {
    summary.textContent = "THIS VEHICLE DID NOT REPORT ANY SUPPORTED MONITORS";
    return;
  }

  progressFill.style.width = `${(ready / supported.length) * 100}%`;
  summary.textContent =
    waiting === 0
      ? `ALL ${supported.length} SUPPORTED MONITORS ARE READY`
      : `${ready} OF ${supported.length} SUPPORTED MONITORS ARE READY | ${waiting} STILL NEED${waiting === 1 ? "S" : ""} TO RUN`;
}

// The header's search box filters the monitors by name.
registerSearch("readiness-tests", {
  placeholder: "SEARCH MONITORS",
  apply: (query) => {
    let matches = 0;
    for (const row of list.children) {
      const match = row.textContent.includes(query);
      row.style.display = match ? "" : "none";
      if (match) matches++;
    }
    return matches;
  },
});

listen("connection-status", (event) => {
  connectionActive = !!event.payload?.connected;
  if (!connectionActive) clearReadinessTests();
});

listen("update-readiness-tests", (event) => {
  // Ignore a delayed response that arrives after the adapter disconnects.
  if (!connectionActive) {
    clearReadinessTests();
    return;
  }

  // The backend sends placeholders named "Unknown" when the vehicle gave
  // no answer; those are not tests.
  tests = (event.payload ?? []).filter((test) => test.name && test.name !== "Unknown");

  addNotification("READINESS TESTS", "Updated I/M readiness test information.");
  render();
});

refreshButton.addEventListener("click", () => {
  if (!connectionActive || !window.connected) {
    clearReadinessTests();
    return;
  }
  emit("get-readiness-tests");
});

exportButton.addEventListener("click", async () => {
  const path = await save({
    title: "Save as JSON",
    defaultPath: "readiness_tests.json",
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  if (!path) return;

  const report = tests.map((test) => ({
    name: test.name,
    available: test.available,
    complete: test.complete,
    status: STATUS_LABELS[statusOf(test)],
  }));

  try {
    await writeFile(path, new TextEncoder().encode(JSON.stringify(report, null, 2)));
    addNotification("READINESS TESTS", "Saved the readiness tests.");
  } catch (error) {
    addNotification("READINESS TESTS", `Could not save the file: ${error}`);
  }
});

render();
