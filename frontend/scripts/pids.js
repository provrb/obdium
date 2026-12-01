// PID List screen: every PID OBDium knows about, whether this vehicle
// supports it, and the user's own custom PIDs.

const { listen, emit } = window.__TAURI__.event;
import { addNotification } from "./features.js";
import { registerSearch, rerunSearch, searchQuery } from "./search.js";

const CUSTOM_PIDS_KEY = "customPids";

const summary = document.getElementById("pid-summary");
const filterButtons = Array.from(document.querySelectorAll("#edit .pid-filter"));
const addButton = document.getElementById("pid-add");
const list = document.getElementById("pid-list");
const emptyMessage = document.getElementById("pid-empty");

const form = document.getElementById("pid-form");
const nameInput = document.getElementById("pid-form-name");
const modeInput = document.getElementById("pid-form-mode");
const pidInput = document.getElementById("pid-form-pid");
const equationInput = document.getElementById("pid-form-equation");
const unitToggle = document.getElementById("pid-form-unit");
const commandPreview = document.getElementById("pid-form-command");
const formHint = document.getElementById("pid-form-hint");
const trackButton = document.getElementById("pid-form-track");
const cancelButton = document.getElementById("pid-form-cancel");

// PIDs from the backend's index: { supported, pid, mode, unit, pidName, formula }
let indexPids = [];

// The user's own PIDs: { name, mode, pid, unit, command, equation }
let customPids = loadCustomPids();

let filter = "all";

// Keys of rows whose details are open, so they stay open across redraws.
const expanded = new Set();

function loadCustomPids() {
  try {
    const saved = JSON.parse(localStorage.getItem(CUSTOM_PIDS_KEY));
    return Array.isArray(saved) ? saved.filter((pid) => pid?.name && pid?.command) : [];
  } catch {
    return [];
  }
}

function saveCustomPids() {
  try {
    localStorage.setItem(CUSTOM_PIDS_KEY, JSON.stringify(customPids));
  } catch {
    // Without storage, custom PIDs simply last until the app closes.
  }
}

// The backend forgets custom PIDs when the app closes, so hand the saved
// ones back to it: shortly after launch, and again on every connection.
function trackSavedPids() {
  customPids.forEach((pid) => emit("track-custom-pid", pid));
}

setTimeout(trackSavedPids, 1500);
listen("connection-status", (event) => {
  if (event.payload.connected) trackSavedPids();
});

// -------------------------------------------------------------------- list

function detail(label, value) {
  const column = document.createElement("div");
  column.className = "pid-detail";

  const labelElement = document.createElement("div");
  labelElement.className = "pid-detail-label";
  labelElement.textContent = label;

  const valueElement = document.createElement("div");
  valueElement.className = "pid-detail-value";
  valueElement.textContent = value || "N/A";

  column.append(labelElement, valueElement);
  return column;
}

// One row of the list. `entry` is the same shape for index and custom PIDs:
// { key, kind, name, mode, pid, equation, unit }
function createRow(entry) {
  const row = document.createElement("div");
  row.className = `pid-row ${entry.kind}`;
  row.dataset.kind = entry.kind;
  row.dataset.search = `${entry.name} ${entry.mode}${entry.pid}`.toUpperCase();

  const main = document.createElement("div");
  main.className = "pid-row-main";

  const name = document.createElement("span");
  name.className = "pid-row-name";
  name.textContent = entry.name.toUpperCase();

  const code = document.createElement("span");
  code.className = "pid-row-code";
  code.textContent = `${entry.mode} ${entry.pid}`.toUpperCase();

  const tag = document.createElement("span");
  tag.className = "pid-row-tag";
  tag.textContent = { supported: "SUPPORTED", unsupported: "NOT SUPPORTED", custom: "CUSTOM" }[entry.kind];

  main.append(name, code, tag);

  const details = document.createElement("div");
  details.className = "pid-row-details";
  details.append(
    detail("MODE", `$${entry.mode}`.toUpperCase()),
    detail("PID", entry.pid.toUpperCase()),
    detail("COMMAND", `${entry.mode}${entry.pid}`.toUpperCase()),
    detail("EQUATION", entry.equation),
    detail("UNIT", entry.unit),
  );

  if (entry.kind === "custom") {
    const remove = document.createElement("button");
    remove.className = "pid-row-remove";
    remove.textContent = "REMOVE";
    remove.addEventListener("click", () => removeCustomPid(entry.name));
    details.appendChild(remove);
  }

  if (expanded.has(entry.key)) row.classList.add("expanded");
  main.addEventListener("click", () => {
    row.classList.toggle("expanded");
    if (row.classList.contains("expanded")) expanded.add(entry.key);
    else expanded.delete(entry.key);
  });

  row.append(main, details);
  return row;
}

function entries() {
  const custom = customPids.map((pid) => ({
    key: `custom:${pid.name}`,
    kind: "custom",
    name: pid.name,
    mode: pid.mode.replace("$", ""),
    pid: pid.pid,
    equation: pid.equation,
    unit: pid.unit,
  }));

  const index = indexPids.map((pid) => ({
    key: `${pid.mode}${pid.pid}`,
    kind: pid.supported ? "supported" : "unsupported",
    name: pid.pidName,
    mode: pid.mode,
    pid: pid.pid,
    equation: pid.formula,
    unit: pid.unit,
  }));

  // The user's own PIDs first, then what the vehicle supports, then the rest.
  const order = { custom: 0, supported: 1, unsupported: 2 };
  return [...custom, ...index].sort((a, b) => order[a.kind] - order[b.kind]);
}

function render() {
  const all = entries();
  list.replaceChildren(...all.map(createRow));

  const count = (kind) => all.filter((entry) => entry.kind === kind).length;
  const counts = {
    all: all.length,
    supported: count("supported"),
    unsupported: count("unsupported"),
    custom: count("custom"),
  };

  for (const button of filterButtons) {
    button.querySelector(".pid-filter-count").textContent = counts[button.dataset.filter];
  }

  if (indexPids.length === 0) {
    summary.textContent = "CONNECT TO A VEHICLE TO SEE WHICH PIDS IT SUPPORTS";
  } else {
    summary.textContent = `THIS VEHICLE SUPPORTS ${counts.supported} OF ${indexPids.length} KNOWN PIDS`;
  }

  // Filters the new rows, and brings the header's match count up to date.
  applyFilter();
  rerunSearch("edit");
}

// Shows the rows that fit both the chosen tab and the header's search, and
// returns how many that is.
function applyFilter() {
  const query = searchQuery("edit");
  let visible = 0;

  for (const row of list.children) {
    const show =
      (filter === "all" || row.dataset.kind === filter) && row.dataset.search.includes(query);
    row.style.display = show ? "" : "none";
    if (show) visible++;
  }

  for (const button of filterButtons) {
    button.classList.toggle("active", button.dataset.filter === filter);
  }

  if (visible > 0) {
    emptyMessage.style.display = "none";
  } else {
    emptyMessage.style.display = "";
    if (list.children.length === 0) {
      emptyMessage.textContent = "NOTHING TO SHOW YET. CONNECT TO A VEHICLE, OR ADD A PID OF YOUR OWN.";
    } else if (filter === "custom" && customPids.length === 0) {
      emptyMessage.textContent = "YOU HAVE NOT ADDED ANY PIDS. CLICK 'ADD PID' TO TRACK ONE OF YOUR OWN.";
    } else {
      emptyMessage.textContent = "NO PIDS MATCH.";
    }
  }

  return visible;
}

registerSearch("edit", {
  placeholder: "SEARCH PIDS BY NAME OR CODE",
  apply: applyFilter,
});

listen("update-pids", (event) => {
  const before = indexPids.filter((pid) => pid.supported).length;
  indexPids = event.payload ?? [];
  const after = indexPids.filter((pid) => pid.supported).length;

  if (before !== after || list.children.length === 0) {
    addNotification("PID INDEX", "Updated list of supported parameter ID's.");
  }
  render();
});

for (const button of filterButtons) {
  button.addEventListener("click", () => {
    filter = button.dataset.filter;
    applyFilter();
    rerunSearch("edit");
  });
}

// -------------------------------------------------------------- custom PIDs

function removeCustomPid(name) {
  customPids = customPids.filter((pid) => pid.name !== name);
  saveCustomPids();
  emit("remove-custom-pid", name);
  expanded.delete(`custom:${name}`);

  // Its card on the dashboard would otherwise sit there, frozen. A reading
  // that was already on its way can put the card back, so clear it again
  // once the backend has had time to stop.
  const removeCard = () => {
    for (const card of document.querySelectorAll("#dashboard-cards .card")) {
      if (card.querySelector("h3")?.textContent.trim().toUpperCase() === name.toUpperCase()) {
        card.remove();
      }
    }
  };
  removeCard();
  setTimeout(removeCard, 2000);

  render();
}

function formValues() {
  return {
    name: nameInput.value.trim(),
    mode: modeInput.value.trim().replace("$", "").toUpperCase(),
    pid: pidInput.value.trim().toUpperCase(),
    equation: equationInput.value.trim().toUpperCase(),
    unit: unitToggle.dataset.value ?? "",
  };
}

// The first thing still wrong with the form, or null when it can be tracked.
function formProblem({ name, mode, pid, equation }) {
  if (!name) return "GIVE THE PID A NAME. IT BECOMES THE TITLE OF ITS CARD ON THE OBD OVERVIEW.";
  if (customPids.some((other) => other.name.toUpperCase() === name.toUpperCase())) {
    return "YOU ALREADY HAVE A PID WITH THAT NAME.";
  }
  if (!/^[0-9A-F]{2}$/.test(mode)) return "MODE IS TWO HEX DIGITS, FOR EXAMPLE 01 OR 22.";
  if (!/^([0-9A-F]{2}){1,3}$/.test(pid)) return "PID IS TWO, FOUR OR SIX HEX DIGITS, FOR EXAMPLE 0C OR 1234.";
  if (!equation) return "ENTER THE EQUATION THAT TURNS THE REPLY INTO A VALUE, FOR EXAMPLE (256*A+B)/4.";
  if (!/^[A-E0-9+\-*/%^().\s]+$/.test(equation)) {
    return "THE EQUATION CAN USE THE BYTES A TO E, NUMBERS, AND + - * / ( ).";
  }
  if (!/[A-E]/.test(equation)) return "THE EQUATION NEEDS AT LEAST ONE REPLY BYTE: A, B, C, D OR E.";
  return null;
}

function showForm() {
  const values = formValues();
  const problem = formProblem(values);

  commandPreview.textContent = values.mode && values.pid ? `${values.mode}${values.pid}` : "--";
  trackButton.disabled = problem !== null;
  formHint.textContent =
    problem ?? `READY. OBDIUM WILL SEND ${values.mode}${values.pid} EVERY SECOND AND SHOW THE RESULT ON THE OBD OVERVIEW.`;
}

function closeForm() {
  form.style.display = "none";
  addButton.disabled = false;
  form.reset();
  unitToggle.dataset.value = "";
  unitToggle.textContent = "NONE";
}

addButton.addEventListener("click", () => {
  form.style.display = "";
  addButton.disabled = true;
  showForm();
  nameInput.focus();
});

cancelButton.addEventListener("click", closeForm);

for (const input of [nameInput, modeInput, pidInput, equationInput]) {
  input.addEventListener("input", showForm);
}
// The unit dropdown is opened and closed by main.js; pick up the choice.
document.getElementById("pid-form-unit-menu").addEventListener("click", (event) => {
  if (event.target.tagName !== "LI") return;
  unitToggle.dataset.value = event.target.dataset.value;
  showForm();
});

form.addEventListener("submit", (event) => {
  event.preventDefault();

  const values = formValues();
  if (formProblem(values) !== null) return;

  const customPid = {
    name: values.name,
    mode: `$${values.mode}`,
    pid: values.pid,
    unit: values.unit,
    command: `${values.mode}${values.pid}`,
    equation: values.equation,
  };

  customPids.push(customPid);
  saveCustomPids();
  emit("track-custom-pid", customPid);
  addNotification("CUSTOM PID", `Now tracking ${customPid.name} on the OBD Overview.`);

  closeForm();
  render();
});

render();
