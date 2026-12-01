// Trouble codes screen: the scanned codes, what each one means, and a
// one-click explanation for this specific car from the AI service picked in
// Settings (an API with the user's key, or an installed agent app).
// Explanations an agent sends over MCP show up here too.

const { listen, emit } = window.__TAURI__.event;
const { save } = window.__TAURI__.dialog;
const { writeFile } = window.__TAURI__.fs;
import { addNotification, btnHoldToActivate } from "./features.js";
import { rerunSearch } from "./search.js";

const header = document.getElementById("dtc-header");
const summary = document.getElementById("dtc-summary");
const list = document.getElementById("dtc-list");
const emptyMessage = document.getElementById("dtc-empty");
const filterButtons = document.querySelectorAll("#dtc-filters .pid-filter");
const scanButton = document.getElementById("dtc-scan-button");
const clearButton = document.getElementById("dtc-clear-button");
const exportButton = document.getElementById("dtc-log-file");

const providerSelect = document.getElementById("ai-provider");
const keyFields = document.getElementById("ai-key-fields");
const keyInput = document.getElementById("ai-api-key");
const keySave = document.getElementById("ai-key-save");
const keyRemove = document.getElementById("ai-key-remove");
const keyGet = document.getElementById("ai-key-get");
const keyStatus = document.getElementById("ai-key-status");

const STATUSES = ["STORED", "PENDING", "PERMANENT"];
const PROVIDER_KEY = "obdium.aiProvider";

// ------------------------------------------------------------------ state

let codes = []; // as sent by the backend's update-dtcs
let scanned = false; // a scan has finished since connecting
let filter = "all";
const openRows = new Set(); // "P0300|STORED"
const explaining = new Set(); // codes waiting on the AI service
const errors = new Map(); // code -> message
let keySetupFor = null; // code whose inline setup is showing
let explainAfterKey = null; // code to explain once a key is saved
let providers = []; // from the backend's ai-status
let chosenProvider = null; // id picked in Settings or the inline setup
try {
  chosenProvider = localStorage.getItem(PROVIDER_KEY);
} catch {
  chosenProvider = null;
}
let vehicle = null; // { make, model, year } once the VIN is decoded

// Explanations are kept per vehicle and code, so opening a code again
// doesn't ask (or pay) again.
const STORE_KEY = "obdium.dtcExplanations";
let saved = {};
try {
  saved = JSON.parse(localStorage.getItem(STORE_KEY) || "{}");
} catch {
  saved = {};
}

const vehicleKey = () =>
  vehicle ? `${vehicle.year}|${vehicle.make}|${vehicle.model}`.toUpperCase() : "UNKNOWN";
const explanationFor = (code) => saved[`${vehicleKey()}|${code}`];

function storeExplanation(shown) {
  saved[`${vehicleKey()}|${shown.code}`] = { ...shown, at: Date.now() };
  try {
    localStorage.setItem(STORE_KEY, JSON.stringify(saved));
  } catch {
    // storage unavailable: keep it for this session only
  }
}

// ---------------------------------------------------------------- helpers

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function button(className, text, onClick) {
  const node = el("button", className, text);
  node.addEventListener("click", (event) => {
    event.stopPropagation();
    onClick(node);
  });
  return node;
}

const known = (value) => value && value !== "??";
const titleCase = (text) =>
  text.toLowerCase().replace(/(^|[\s-])\S/g, (c) => c.toUpperCase());

// "2013 Volkswagen Golf", or null before the VIN is decoded
function carName() {
  if (!vehicle || !known(vehicle.make)) return null;
  return [vehicle.year, titleCase(vehicle.make), known(vehicle.model) ? vehicle.model : null]
    .filter(Boolean)
    .join(" ");
}

function currentProvider() {
  return (
    providers.find((p) => p.id === chosenProvider) ||
    providers.find((p) => p.ready) ||
    providers[0] || { id: "claude", name: "Claude", kind: "api", ready: false }
  );
}

function chooseProvider(id) {
  chosenProvider = id;
  try {
    localStorage.setItem(PROVIDER_KEY, id);
  } catch {
    // not remembered across restarts
  }
  showSettings();
  render();
}

function providerOptions(selected) {
  const select = el("select", "ai-select");
  for (const p of providers) {
    const option = el("option", null, `${p.name} (${p.kind === "api" ? "API key" : "installed app"})`);
    option.value = p.id;
    option.selected = p.id === selected.id;
    select.append(option);
  }
  return select;
}

const hasDescription = (dtc) => dtc.description && dtc.description.toLowerCase() !== "none";
const sentence = (text) => text.charAt(0).toUpperCase() + text.slice(1);

// ------------------------------------------------------------------ rows

function codeMeta(dtc) {
  const parts = [dtc.offline?.system || dtc.location];
  if (dtc.offline?.area) parts.push(sentence(dtc.offline.area));
  return parts.filter(Boolean).join(" · ");
}

function createRow(dtc) {
  const id = `${dtc.name}|${dtc.status}`;
  const open = openRows.has(id);
  const row = el("div", `dtc-row status-${dtc.status.toLowerCase()}`);
  row.classList.toggle("open", open);

  const head = el("button", "dtc-row-head");
  head.setAttribute("aria-expanded", open);
  head.addEventListener("click", () => {
    if (openRows.has(id)) openRows.delete(id);
    else openRows.add(id);
    render();
  });

  const text = el("span", "dtc-row-text");
  text.append(
    el("span", "dtc-desc", hasDescription(dtc) ? dtc.description : "No description available"),
    el("span", "dtc-meta", codeMeta(dtc)),
  );

  head.append(
    el("span", "dtc-code", dtc.name),
    text,
    el("span", "dtc-tag", sentence(dtc.status.toLowerCase())),
    el("span", "dtc-chevron"),
  );

  row.append(head);
  if (open) row.append(createDetail(dtc));
  return row;
}

function createDetail(dtc) {
  const detail = el("div", "dtc-detail");

  // What OBDium knows without any AI: plain facts, one short paragraph.
  const facts = el("p", "dtc-facts");
  if (dtc.statusMeaning) facts.append(dtc.statusMeaning);
  if (dtc.offline && !dtc.offline.generic) {
    const make = known(vehicle?.make) ? titleCase(vehicle.make) : "your car's make";
    facts.append(
      " ",
      el(
        "span",
        "dtc-facts-note",
        `This is a manufacturer-specific code, so its meaning depends on the make and the description above may not apply to ${make}.`,
      ),
    );
  }
  if (facts.childNodes.length) detail.append(facts);

  detail.append(createExplanationArea(dtc));
  return detail;
}

// ---------------------------------------------------------- explanations

function createExplanationArea(dtc) {
  const code = dtc.name;
  const shown = explanationFor(code);

  if (explaining.has(code)) {
    const busy = el("div", "dtc-explaining");
    const car = carName();
    busy.append(
      el(
        "span",
        null,
        `Explaining ${code}${car ? ` for your ${car}` : ""} with ${currentProvider().name}…`,
      ),
      el("div", "dtc-progress"),
    );
    return busy;
  }

  if (shown) return createExplanation(dtc, shown);

  const area = el("div", "dtc-explain");
  if (keySetupFor === code) {
    area.append(createKeySetup(code));
    return area;
  }

  if (errors.has(code)) area.append(el("p", "dtc-error", errors.get(code)));

  const row = el("div", "dtc-explain-row");
  row.append(button("btn dtc-primary", "EXPLAIN", () => explain(code)));
  const car = carName();
  const provider = currentProvider();
  row.append(
    el(
      "span",
      "dtc-explain-note",
      `What it means on ${car ? `your ${car}` : "your car"}, likely causes, and what to check first.` +
        (provider.ready ? ` Uses ${provider.name}.` : ""),
    ),
  );
  area.append(row);
  return area;
}

// Shown in place when the chosen AI service isn't ready yet: pick one, and
// paste a key (APIs) or confirm the app is installed (agent apps).
function createKeySetup(code) {
  const provider = currentProvider();
  const box = el("div", "dtc-key-setup");
  box.append(el("div", "dtc-section-title", "CHOOSE AN AI"));

  const select = providerOptions(provider);
  select.addEventListener("change", () => chooseProvider(select.value));
  box.append(select);

  if (provider.kind === "api") {
    box.append(
      el(
        "p",
        "dtc-key-text",
        `Paste your ${provider.name} API key. You only do this once. Each explanation costs a few cents on your ${provider.name} account, and the key is stored in your system keychain.`,
      ),
    );
    const row = el("div", "dtc-key-row");
    const input = el("input", "ai-key-input");
    input.type = "password";
    input.placeholder = `Paste your ${provider.name} API key`;
    input.autocomplete = "off";
    input.spellcheck = false;
    const saveKey = () => {
      const key = input.value.trim();
      if (!key) return input.focus();
      explainAfterKey = code;
      emit("set-api-key", { provider: provider.id, key });
    };
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") saveKey();
    });
    row.append(input, button("btn dtc-primary", "SAVE AND EXPLAIN", saveKey));
    box.append(row);
    setTimeout(() => input.focus(), 0);
  } else {
    box.append(
      el(
        "p",
        "dtc-key-text",
        provider.ready
          ? `${provider.name} is installed. OBDium runs it in the background with your existing sign-in, in an empty folder with no access to your files.`
          : `${provider.name} isn't installed on this computer. Install it and sign in, then check again.`,
      ),
    );
    if (provider.ready) {
      box.append(button("btn dtc-primary", "EXPLAIN", () => explain(code)));
    }
  }

  if (errors.has(code)) box.append(el("p", "dtc-error", errors.get(code)));

  const foot = el("div", "dtc-key-actions");
  if (provider.keyUrl) {
    // Opens the key page in the user's browser, not the app window.
    foot.append(
      button("dtc-small-btn", "GET A KEY", () => window.__TAURI__.shell?.open(provider.keyUrl)),
    );
  } else if (!provider.ready) {
    foot.append(button("dtc-small-btn", "CHECK AGAIN", () => emit("get-ai-status")));
  }
  foot.append(
    button("dtc-small-btn", "CANCEL", () => {
      keySetupFor = null;
      errors.delete(code);
      render();
    }),
  );
  box.append(foot);
  return box;
}

function section(title, ...content) {
  const node = el("section", "dtc-section");
  node.append(el("div", "dtc-section-title", title), ...content);
  return node;
}

const SEVERITY = {
  low: "Low priority. It can wait.",
  moderate: "Fix soon.",
  high: "Fix now. It can cause damage or make the car unsafe.",
};

function createExplanation(dtc, shown) {
  const e = shown.explanation;
  const box = el("div", "dtc-answer");

  box.append(section("WHAT IT MEANS", el("p", null, e.summary)));

  const drive = el("p");
  drive.append(el("span", `dtc-severity sev-${e.severity}`, SEVERITY[e.severity] || ""));
  if (e.drive_advice) drive.append(" ", e.drive_advice);
  box.append(section("SAFE TO DRIVE?", drive));

  if (e.likely_causes.length) {
    const ol = el("ol", "dtc-list-numbered");
    for (const c of e.likely_causes) {
      const li = el("li");
      const cause = /[.!?:]$/.test(c.cause.trim()) ? c.cause.trim() : `${c.cause.trim()}.`;
      li.append(el("span", "dtc-cause", cause), " ", el("span", null, c.detail));
      ol.append(li);
    }
    box.append(section("LIKELY CAUSES", ol));
  }

  if (e.checks.length) {
    const ol = el("ol", "dtc-list-numbered");
    for (const check of e.checks) ol.append(el("li", null, check));
    box.append(section("CHECK FIRST", ol));
  }

  if (e.vehicle_notes && e.vehicle_notes.trim()) {
    const car = carName();
    box.append(section(car ? `ON THE ${car.toUpperCase()}` : "ON THIS CAR", el("p", null, e.vehicle_notes)));
  }

  if (e.confidence === "low") {
    box.append(
      el(
        "p",
        "dtc-caution",
        "The AI wasn't sure what this code means on your car, so treat this as a starting point.",
      ),
    );
  }

  const by =
    shown.source === "agent"
      ? `Explained by ${shown.by || "your agent"} over MCP`
      : `Explained by ${shown.by || "AI"}`;
  const car = carName();
  const foot = el("div", "dtc-answer-foot");
  foot.append(
    el(
      "span",
      null,
      `${by}${car ? ` for your ${car}` : ""}. Check before replacing parts.`,
    ),
    button("dtc-small-btn", "EXPLAIN AGAIN", () => explain(dtc.name, true)),
  );
  box.append(foot);
  return box;
}

function explain(code, again = false) {
  errors.delete(code);
  const provider = currentProvider();
  if (!provider.ready) {
    keySetupFor = code;
    render();
    return;
  }
  keySetupFor = null;
  if (again) delete saved[`${vehicleKey()}|${code}`];
  explaining.add(code);
  render();
  emit("explain-dtc", { code, provider: provider.id });
}

listen("dtc-explanation", (event) => {
  const shown = event.payload;
  storeExplanation(shown);
  explaining.delete(shown.code);
  errors.delete(shown.code);

  // An agent may explain a code the user hasn't opened; open it.
  const dtc = codes.find((c) => c.name === shown.code);
  if (dtc) openRows.add(`${dtc.name}|${dtc.status}`);
  render();

  if (shown.source === "agent") {
    addNotification("CODE EXPLAINED", `Your agent explained ${shown.code}.`);
  }
});

listen("dtc-explanation-error", (event) => {
  const { code, error } = event.payload;
  explaining.delete(code);
  errors.set(code, error);
  render();
});

// ----------------------------------------------------------------- render

function render() {
  const counts = { all: codes.length, STORED: 0, PENDING: 0, PERMANENT: 0 };
  for (const dtc of codes) counts[dtc.status] = (counts[dtc.status] || 0) + 1;
  document.querySelectorAll("#dtc-filters [data-count]").forEach((node) => {
    node.textContent = counts[node.dataset.count] ?? 0;
  });
  filterButtons.forEach((b) => b.classList.toggle("active", b.dataset.filter === filter));

  const order = { STORED: 0, PERMANENT: 1, PENDING: 2 };
  const visible = codes
    .filter((dtc) => filter === "all" || dtc.status === filter)
    .sort((a, b) => order[a.status] - order[b.status] || a.name.localeCompare(b.name));

  list.replaceChildren(...visible.map(createRow));

  header.textContent = `DIAGNOSTIC TROUBLE CODES (${codes.length})`;
  if (!scanned) {
    summary.textContent = "SCAN FOR CODES, SEE WHAT THEY MEAN, CLEAR THEM, OR EXPORT TO FILE";
  } else if (codes.length === 0) {
    summary.textContent = "NO TROUBLE CODES FOUND";
  } else {
    summary.textContent = STATUSES.map((s) => `${counts[s]} ${s}`).join(" | ");
  }

  emptyMessage.style.display = codes.length ? "none" : "block";
  emptyMessage.classList.toggle("all-clear", scanned && codes.length === 0);
  emptyMessage.textContent = !scanned
    ? "CONNECT TO A VEHICLE AND PRESS SCAN TO READ ITS TROUBLE CODES."
    : "NO STORED, PENDING OR PERMANENT CODES. NOTHING TO FIX RIGHT NOW.";

  exportButton.disabled = codes.length === 0;
  rerunSearch("view-dtcs");
}

filterButtons.forEach((b) =>
  b.addEventListener("click", () => {
    filter = b.dataset.filter;
    render();
  }),
);

listen("update-dtcs", (event) => {
  codes = Array.isArray(event.payload) ? event.payload : [];
  scanned = true;
  scanButton.disabled = false;
  scanButton.textContent = "SCAN";

  // Open the only code straight away; it's what the user wants to read.
  if (codes.length === 1) openRows.add(`${codes[0].name}|${codes[0].status}`);
  render();

  if (window.autoSaveCodes) exportDtcs(true);
});

listen("vehicle-details", (event) => {
  const { make, model, year } = event.payload;
  vehicle = { make, model, year };
  render();
});

listen("connection-status", (event) => {
  if (!event.payload.connected) {
    codes = [];
    scanned = false;
    vehicle = null;
    openRows.clear();
    explaining.clear();
    errors.clear();
    keySetupFor = null;
    render();
  }
});

// ------------------------------------------------------- scan/clear/export

scanButton.addEventListener("click", () => {
  if (!window.connected) {
    addNotification("TROUBLE CODES", "Connect to a vehicle first.");
    return;
  }
  scanButton.disabled = true;
  scanButton.textContent = "SCANNING…";
  emit("get-dtcs");
});

export function clearDtcs() {
  if (!window.connected) {
    addNotification("TROUBLE CODES", "Connect to a vehicle first.");
    return;
  }
  emit("clear-dtcs");
  addNotification(
    "TROUBLE CODES",
    "Asked the car to clear its codes. Permanent codes stay until the car re-tests and passes.",
  );
  // Read back what is left (permanent codes, or anything that returned).
  setTimeout(() => emit("get-dtcs"), 1500);
}

btnHoldToActivate(clearButton, document.getElementById("btn-hold-fill"), clearDtcs);

export async function exportDtcs(autoSave) {
  const rows = codes.map((dtc) => {
    const shown = explanationFor(dtc.name);
    return {
      code: dtc.name,
      status: dtc.status,
      description: dtc.description,
      system: dtc.offline?.system || dtc.location,
      area: dtc.offline?.area ?? null,
      generic: dtc.offline?.generic ?? null,
      explanation: shown ? { from: shown.by || shown.source, ...shown.explanation } : null,
    };
  });

  let path = "./dtc_log.json";
  if (!autoSave) {
    path = await save({
      title: "Save as JSON",
      defaultPath: "dtc_log.json",
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (!path) return;
  }

  await writeFile({ path, contents: JSON.stringify(rows, null, 2) });
}

exportButton.addEventListener("click", () => exportDtcs(false));

// ---------------------------------------------------- Settings: AI service

function showSettings() {
  const provider = currentProvider();
  if (providers.length) providerSelect.value = provider.id;
  const api = provider.kind === "api";
  keyFields.style.display = api ? "flex" : "none";
  keyInput.placeholder = `Paste your ${provider.name} API key`;
  keyRemove.disabled = !(api && provider.ready);

  if (api) {
    keyStatus.textContent = provider.ready
      ? `${provider.name} key saved (${provider.keyHint}). Uses ${provider.model}. Each explanation costs a few cents on your ${provider.name} account.`
      : `No ${provider.name} key saved.`;
  } else {
    keyStatus.textContent = provider.ready
      ? `${provider.name} is installed. OBDium runs it in the background with your existing sign-in, with no access to your files.`
      : `${provider.name} isn't installed on this computer.`;
  }
  keyStatus.className = `ai-key-status${provider.ready ? " ok" : ""}`;
}

function showAiStatus(status) {
  providers = status.providers || [];
  showSettings();
  if (status.error) {
    keyStatus.textContent = status.error;
    keyStatus.className = "ai-key-status error";
  }

  // Finish what the inline setup started.
  if (explainAfterKey) {
    const code = explainAfterKey;
    explainAfterKey = null;
    if (!status.error && currentProvider().ready) {
      keySetupFor = null;
      explain(code);
      return;
    }
    errors.set(code, status.error || "The key couldn't be saved.");
  }
  render();
}

listen("ai-status", (event) => showAiStatus(event.payload));

providerSelect.addEventListener("change", () => chooseProvider(providerSelect.value));
keySave.addEventListener("click", () => {
  const key = keyInput.value.trim();
  if (!key) return;
  emit("set-api-key", { provider: currentProvider().id, key });
  keyInput.value = "";
});
keyInput.addEventListener("keydown", (event) => {
  if (event.key === "Enter") keySave.click();
});
keyRemove.addEventListener("click", () => emit("clear-api-key", { provider: currentProvider().id }));
keyGet.addEventListener("click", () => {
  const url = currentProvider().keyUrl;
  if (url) window.__TAURI__.shell?.open(url);
});

// The backend starts listening a moment after the page loads.
let aiStatusReceived = false;
listen("ai-status", () => (aiStatusReceived = true));
const aiPoll = setInterval(() => {
  if (aiStatusReceived) return clearInterval(aiPoll);
  emit("get-ai-status");
}, 700);

render();
