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

const providerHost = document.getElementById("ai-provider");
const keyFields = document.getElementById("ai-key-fields");
const keyInput = document.getElementById("ai-api-key");
const keySave = document.getElementById("ai-key-save");
const keyRemove = document.getElementById("ai-key-remove");
const keyGet = document.getElementById("ai-key-get");
const keyStatus = document.getElementById("ai-key-status");

const STATUSES = ["STORED", "PENDING", "PERMANENT"];
const STATUS_LABELS = {
  STORED: "Confirmed (Stored)",
  PENDING: "Pending",
  PERMANENT: "Permanent",
};
const PROVIDER_KEY = "obdium.aiProvider";

// ------------------------------------------------------------------ state

let codes = []; // as sent by the backend's update-dtcs
let scanned = false; // a scan has finished since connecting
let filter = "all";
const openRows = new Set(); // "P0300|STORED"
const explaining = new Set(); // codes waiting on the AI service
const partials = new Map(); // code -> the explanation written so far
const errors = new Map(); // code -> message
let keySetupFor = null; // code whose inline setup is showing
let explainAfterKey = null; // code to explain once a key is saved or sign-in is done
let signingIn = null; // id of the app whose browser sign-in is in progress
const NOT_SIGNED_IN = "Claude Code isn't signed in."; // as sent by the backend
let providers = []; // from the backend's ai-status
let chosenProvider = null; // id picked in Settings or the inline setup
try {
  chosenProvider = localStorage.getItem(PROVIDER_KEY);
} catch {
  chosenProvider = null;
}
let vehicle = null; // { make, model, year } once the VIN is decoded
let freezeFrame = null; // { code, readings: [{ name, value }] } from the last scan
let scannedAt = null; // when the last scan finished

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
  vehicle ? `${vehicle.year}|${vehicle.make}|${vehicle.model}`.toUpperCase() : "Unknown";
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

const providerLabel = (p) =>
  `${p.name} (${p.kind === "api" ? "API key" : "installed app"})`.toUpperCase();

// The app's dropdown (as on the Connect screen), listing the AI services.
function providerDropdown(selected, onChoose) {
  const box = el("div", "dropdown ai-dropdown");
  const toggle = el("button", "dropdown-toggle", providerLabel(selected));
  toggle.type = "button";
  const menu = el("ul", "dropdown-menu");
  for (const p of providers) {
    const item = el("li", null, providerLabel(p));
    item.dataset.value = p.id;
    menu.append(item);
  }

  toggle.addEventListener("click", (event) => {
    event.stopPropagation();
    const open = menu.style.display === "block";
    document.querySelectorAll(".dropdown-menu").forEach((m) => (m.style.display = "none"));
    menu.style.display = open ? "none" : "block";
  });
  menu.addEventListener("click", (event) => {
    event.stopPropagation();
    if (event.target.tagName !== "LI") return;
    menu.style.display = "none";
    onChoose(event.target.dataset.value);
  });

  box.append(toggle, menu);
  return box;
}

const hasDescription = (dtc) => dtc.description && dtc.description.toLowerCase() !== "none";
const sentence = (text) => text.charAt(0).toUpperCase() + text.slice(1);

// ------------------------------------------------------------------ rows

function codeMeta(dtc) {
  const parts = [dtc.offline?.system || dtc.location];
  if (dtc.offline?.area) parts.push(sentence(dtc.offline.area));
  return parts.filter(Boolean).join(" · ");
}

const COPY_ICON =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/></svg>';
const COPIED_ICON =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12l5 5 9-10"/></svg>';

// Copies the code (e.g. "P0301") without opening or closing the row.
function copyButton(code) {
  const node = button("dtc-copy", undefined, async () => {
    let copied = true;
    try {
      await navigator.clipboard.writeText(code);
    } catch {
      copied = false;
    }
    node.classList.add(copied ? "copied" : "failed");
    if (copied) node.innerHTML = COPIED_ICON;
    node.title = copied ? "Copied" : "Couldn't copy";
    setTimeout(() => {
      node.classList.remove("copied", "failed");
      node.innerHTML = COPY_ICON;
      node.title = `Copy ${code}`;
    }, 1200);
  });
  node.innerHTML = COPY_ICON;
  node.title = `Copy ${code}`;
  node.setAttribute("aria-label", `Copy ${code}`);
  return node;
}

function createRow(dtc) {
  const id = `${dtc.name}|${dtc.status}`;
  const open = openRows.has(id);
  const row = el("div", `dtc-row status-${dtc.status.toLowerCase()}`);
  row.classList.toggle("open", open);

  // A div acting as a button, so the copy button can sit inside it.
  const head = el("div", "dtc-row-head");
  head.setAttribute("role", "button");
  head.tabIndex = 0;
  head.setAttribute("aria-expanded", open);
  const toggle = () => {
    if (openRows.has(id)) openRows.delete(id);
    else openRows.add(id);
    render();
  };
  head.addEventListener("click", toggle);
  head.addEventListener("keydown", (event) => {
    if (event.target !== head || (event.key !== "Enter" && event.key !== " ")) return;
    event.preventDefault();
    toggle();
  });

  const codeBox = el("span", "dtc-code-box");
  codeBox.append(el("span", "dtc-code", dtc.name), copyButton(dtc.name));

  const text = el("span", "dtc-row-text");
  text.append(
    el("span", "dtc-desc", hasDescription(dtc) ? dtc.description : "No description available"),
    el("span", "dtc-meta", codeMeta(dtc)),
  );

  head.append(
    el("span", "dtc-letter", dtc.name.charAt(0)),
    codeBox,
    text,
    el("span", "dtc-tag", STATUS_LABELS[dtc.status] || dtc.status),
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

  const snapshot = freezeFrameFor(dtc);
  if (snapshot) detail.append(createFreezeFrame(snapshot));

  // Nothing AI is shown when it is switched off in Settings.
  if (!window.hideAi) {
    const slot = el("div", "dtc-explain-slot");
    slot.dataset.code = dtc.name;
    slot.append(createExplanationArea(dtc));
    detail.append(slot);
  }
  return detail;
}

// The car saves one snapshot of its sensors when a code is set (the freeze
// frame). It belongs to the stored code that caused it.
function freezeFrameFor(dtc) {
  if (!freezeFrame || freezeFrame.code !== dtc.name || dtc.status !== "STORED") return null;
  return freezeFrame.readings?.length ? freezeFrame : null;
}

function createFreezeFrame(snapshot) {
  const box = el("section", "dtc-freeze");
  box.append(
    el("div", "dtc-section-title", "When this code was set"),
    el(
      "p",
      "dtc-freeze-note",
      "What the car's sensors read at the moment it saved this code. Useful for repeating the conditions on a test drive.",
    ),
  );
  const grid = el("dl", "dtc-freeze-grid");
  for (const reading of snapshot.readings) {
    const item = el("div", "dtc-freeze-item");
    item.append(el("dt", null, reading.name), el("dd", null, reading.value));
    grid.append(item);
  }
  box.append(grid);
  return box;
}

// ---------------------------------------------------------- explanations

function createExplanationArea(dtc) {
  const code = dtc.name;
  const shown = explanationFor(code);

  if (explaining.has(code)) {
    // Once the first words arrive, show the explanation as it is written.
    const partial = partials.get(code);
    if (partial?.summary) return createExplanation(dtc, { explanation: partial }, true);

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
  // While the setup popup is open for this code, it shows any error itself.
  if (errors.has(code) && setupCode() !== code) {
    area.append(el("p", "dtc-error", errors.get(code)));
  }

  const row = el("div", "dtc-explain-row");
  row.append(button("btn dtc-primary", "Explain", () => explain(code)));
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

// The code the setup popup is open for: the one whose EXPLAIN was pressed
// while no AI service was ready, or one that just failed because the app's
// sign-in expired.
function setupCode() {
  if (window.hideAi) return null;
  if (keySetupFor) return keySetupFor;
  if (!currentProvider().needsSignIn) return null;
  for (const [code, error] of errors) if (error === NOT_SIGNED_IN) return code;
  return null;
}

function closeSetup() {
  const code = setupCode();
  keySetupFor = null;
  explainAfterKey = null;
  signingIn = null;
  if (code) errors.delete(code);
  render();
}

// The setup as a popup over the screen, with everything behind it dimmed.
// Clicking the dimmed area, CANCEL or Escape closes it.
const screenNode = document.getElementById("view-dtcs");
let setupBackdrop = null;

function renderSetupPopup() {
  const code = setupCode();
  // Keep what's typed in the key box when the popup is redrawn.
  const typed = setupBackdrop?.querySelector(".ai-key-input")?.value;
  const wasOpen = setupBackdrop !== null;
  setupBackdrop?.remove();
  setupBackdrop = null;
  if (!code) return;

  // Fade in when it opens, not every time it is redrawn.
  setupBackdrop = el("div", `dtc-modal-backdrop${wasOpen ? "" : " opening"}`);
  setupBackdrop.addEventListener("mousedown", (event) => {
    if (event.target === setupBackdrop) closeSetup();
  });

  const popup = el("div", "dtc-modal");
  popup.setAttribute("role", "dialog");
  popup.setAttribute("aria-modal", "true");
  popup.setAttribute("aria-label", `Explain ${code}`);

  const dtc = codes.find((c) => c.name === code);
  const head = el("div", "dtc-modal-head");
  head.append(el("div", "dtc-modal-title", `EXPLAIN ${code}`));
  if (dtc && hasDescription(dtc)) head.append(el("div", "dtc-modal-sub", dtc.description));

  popup.append(head, createKeySetup(code));
  setupBackdrop.append(popup);
  screenNode.append(setupBackdrop);

  const input = setupBackdrop.querySelector(".ai-key-input");
  if (input && typed) input.value = typed;
}

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && setupBackdrop) closeSetup();
});

// Shown in the popup when the chosen AI service isn't ready yet: pick one, and
// paste a key (APIs), sign in (an installed app that is signed out) or
// confirm the app is installed. Laid out like the PID List's custom PID
// form: labelled fields, then a footer with the buttons on the right.
function createKeySetup(code) {
  const provider = currentProvider();
  const box = el("div", "dtc-key-setup");
  const fields = el("div", "dtc-key-fields");
  const actions = []; // footer buttons, the main one last
  let text;

  const field = (label, control, className) => {
    const node = el("div", `dtc-key-field${className ? ` ${className}` : ""}`);
    node.append(el("span", "dtc-key-label", label), control);
    return node;
  };
  fields.append(field("AI service", providerDropdown(provider, chooseProvider)));

  if (provider.kind === "api") {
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
    fields.append(field("API key", input, "grow"));
    setTimeout(() => input.focus(), 0);

    text = `You only do this once. Each explanation costs a few cents on your ${provider.name} account, and the key is stored in your system keychain.`;
    // Opens the key page in the user's browser, not the app window.
    actions.push(
      button("btn", "Get a key", () => window.__TAURI__.shell?.open(provider.keyUrl)),
      button("btn", "Save and explain", saveKey),
    );
  } else if (provider.needsSignIn) {
    // Installed but signed out: one click opens the app's own sign-in page
    // in the browser, and the code is explained as soon as that's done.
    if (signingIn === provider.id) {
      text = `Finish signing in to ${provider.name} in your browser. OBDium will explain ${code} as soon as you're done.`;
    } else {
      text = `${provider.name} is installed but not signed in. Sign in once in your browser and OBDium will explain ${code} straight away.`;
      actions.push(
        button("btn", "Sign in and explain", () => {
          errors.delete(code);
          explainAfterKey = code;
          signingIn = provider.id;
          emit("ai-sign-in", { provider: provider.id });
          render();
        }),
      );
    }
  } else if (provider.ready) {
    text = `${provider.name} is installed. OBDium runs it in the background with your existing sign-in, in an empty folder with no access to your files.`;
    actions.push(button("btn", "Explain", () => explain(code)));
  } else {
    text = `${provider.name} isn't installed on this computer. Install it and sign in, then check again.`;
    actions.push(button("btn", "Check again", () => emit("get-ai-status")));
  }

  box.append(fields, el("p", "dtc-key-text", text));
  if (signingIn === provider.id) box.append(el("div", "dtc-progress"));

  // "Not signed in" is already what this box says.
  const error = errors.get(code);
  const showError = error && !(provider.needsSignIn && error === NOT_SIGNED_IN);

  const foot = el("div", "dtc-key-footer");
  foot.append(
    el("div", "dtc-key-hint", showError ? error : ""),
    button("btn", "Cancel", closeSetup),
    ...actions,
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

// `writing` is true while the explanation is still streaming in: later
// fields may be missing or cut off mid-word, so each one is shown only once
// there is something of it.
function createExplanation(dtc, shown, writing = false) {
  const e = shown.explanation;
  const box = el("div", "dtc-answer");

  box.append(section("What it means", el("p", null, e.summary)));

  // The severity is one word; wait for all of it.
  const severity = SEVERITY[e.severity];
  if (severity || e.drive_advice) {
    const drive = el("p");
    if (severity) drive.append(el("span", `dtc-severity sev-${e.severity}`, severity));
    if (e.drive_advice) drive.append(" ", e.drive_advice);
    box.append(section("Safe to drive?", drive));
  }

  const causes = (e.likely_causes || []).filter((c) => c && c.cause);
  if (causes.length) {
    const ol = el("ol", "dtc-list-numbered");
    for (const c of causes) {
      const li = el("li");
      const name = c.cause.trim();
      // While the cause itself is being written, don't end it for the AI.
      const cause = /[.!?:]$/.test(name) || c.detail === undefined ? name : `${name}.`;
      li.append(el("span", "dtc-cause", cause), " ", el("span", null, c.detail || ""));
      ol.append(li);
    }
    box.append(section("Likely causes", ol));
  }

  const checks = (e.checks || []).filter((check) => typeof check === "string" && check);
  if (checks.length) {
    const ol = el("ol", "dtc-list-numbered");
    for (const check of checks) ol.append(el("li", null, check));
    box.append(section("Check first", ol));
  }

  if (e.vehicle_notes && e.vehicle_notes.trim()) {
    const car = carName();
    box.append(section(car ? `ON THE ${car.toUpperCase()}` : "On this car", el("p", null, e.vehicle_notes)));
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

  if (writing) {
    const foot = el("div", "dtc-answer-foot writing");
    foot.append(el("span", null, `${currentProvider().name} is writing…`), el("div", "dtc-progress"));
    box.append(foot);
    return box;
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
    button("dtc-small-btn", "Explain again", () => explain(dtc.name, true)),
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
  partials.delete(code);
  explaining.add(code);
  render();
  emit("explain-dtc", { code, provider: provider.id });
}

// The explanation so far, a few times a second while it is being written.
// Only this code's explanation is redrawn, so the rest of the list stays
// put (and stays clickable) meanwhile.
listen("dtc-explanation-partial", (event) => {
  const { code, explanation } = event.payload;
  if (!explaining.has(code) || !explanation) return;

  const first = !partials.get(code)?.summary;
  partials.set(code, explanation);
  const dtc = codes.find((c) => c.name === code);
  if (!dtc) return;
  for (const slot of list.querySelectorAll(".dtc-explain-slot")) {
    if (slot.dataset.code === code) slot.replaceChildren(createExplanationArea(dtc));
  }
  // The search may be filtering on text that just appeared.
  if (first) rerunSearch("view-dtcs");
});

listen("dtc-explanation", (event) => {
  const shown = event.payload;
  storeExplanation(shown);
  partials.delete(shown.code);
  explaining.delete(shown.code);
  errors.delete(shown.code);

  // An agent may explain a code the user hasn't opened; open it.
  const dtc = codes.find((c) => c.name === shown.code);
  if (dtc) openRows.add(`${dtc.name}|${dtc.status}`);
  render();

  if (shown.source === "agent" && !window.hideAi) {
    addNotification("Code explained", `Your agent explained ${shown.code}.`);
  }
});

listen("dtc-explanation-error", (event) => {
  const { code, error } = event.payload;
  explaining.delete(code);
  partials.delete(code);
  errors.set(code, error);
  render();
  // A sign-in can expire after the app last checked; look again so the
  // SIGN IN button is offered.
  if (error === NOT_SIGNED_IN) emit("get-ai-status");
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

  header.textContent = `Diagnostic trouble codes (${codes.length})`;
  if (!scanned) {
    summary.textContent = "Scan for codes, see what they mean, clear them, or export to file";
  } else if (codes.length === 0) {
    summary.textContent = "No trouble codes found";
  } else {
    summary.textContent = STATUSES.map((s) => `${counts[s]} ${STATUS_LABELS[s]}`).join(" | ");
  }

  emptyMessage.style.display = codes.length ? "none" : "block";
  emptyMessage.classList.toggle("all-clear", scanned && codes.length === 0);
  emptyMessage.textContent = !scanned
    ? "Connect to a vehicle and press scan to read its trouble codes."
    : "No stored, pending or permanent codes. Nothing to fix right now.";

  exportButton.disabled = codes.length === 0;
  renderSetupPopup();
  rerunSearch("view-dtcs");
}

filterButtons.forEach((b) =>
  b.addEventListener("click", () => {
    filter = b.dataset.filter;
    render();
  }),
);

// Sent just before the codes of a scan.
listen("freeze-frame", (event) => {
  freezeFrame = event.payload || null;
});

listen("update-dtcs", (event) => {
  codes = Array.isArray(event.payload) ? event.payload : [];
  scanned = true;
  scannedAt = new Date();
  scanButton.disabled = false;
  scanButton.textContent = "Scan";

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
    freezeFrame = null;
    openRows.clear();
    explaining.clear();
    partials.clear();
    errors.clear();
    keySetupFor = null;
    render();
  }
});

// ------------------------------------------------------- scan/clear/export

scanButton.addEventListener("click", () => {
  if (!window.connected) {
    addNotification("Trouble codes", "Connect to a vehicle first.");
    return;
  }
  scanButton.disabled = true;
  scanButton.textContent = "SCANNING…";
  freezeFrame = null;
  emit("get-dtcs", { allModules: Boolean(window.scanAllModules) });
});

export function clearDtcs() {
  if (!window.connected) {
    addNotification("Trouble codes", "Connect to a vehicle first.");
    return;
  }
  emit("clear-dtcs");
  addNotification(
    "Trouble codes",
    "Asked the car to clear its codes. Permanent codes stay until the car re-tests and passes.",
  );
  // Read back what is left (permanent codes, or anything that returned).
  setTimeout(() => emit("get-dtcs", { allModules: Boolean(window.scanAllModules) }), 1500);
}

btnHoldToActivate(clearButton, document.getElementById("btn-hold-fill"), clearDtcs);

function exportRows() {
  return codes.map((dtc) => {
    const shown = window.hideAi ? null : explanationFor(dtc.name);
    return {
      code: dtc.name,
      status: dtc.status,
      description: hasDescription(dtc) ? dtc.description : null,
      system: dtc.offline?.system || dtc.location,
      area: dtc.offline?.area ?? null,
      generic: dtc.offline?.generic ?? null,
      freezeFrame: freezeFrameFor(dtc)?.readings ?? null,
      explanation: shown ? { from: shown.by || shown.source, ...shown.explanation } : null,
    };
  });
}

// A plain text report to hand to a mechanic or paste into a forum post.
function textReport() {
  const lines = [];
  const rule = (title) => lines.push("", title, "-".repeat(title.length));
  // Wraps at about 76 characters so it reads well anywhere. A `marker`
  // ("1. ") starts the first line, and later lines line up after it.
  const wrap = (text, indent, marker = "") => {
    const words = String(text).split(/\s+/).filter(Boolean);
    let prefix = indent + marker;
    let line = "";
    for (const word of words) {
      if (line && (prefix + line + " " + word).length > 76) {
        lines.push(prefix + line);
        prefix = indent + " ".repeat(marker.length);
        line = word;
      } else {
        line = line ? `${line} ${word}` : word;
      }
    }
    if (line) lines.push(prefix + line);
  };

  lines.push("OBDium trouble code report");
  const car = carName();
  if (car) lines.push(`Vehicle: ${car}`);
  const when = scannedAt || new Date();
  lines.push(
    `Scanned: ${when.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}`,
  );

  const counts = STATUSES.map((s) => `${codes.filter((c) => c.status === s).length} ${STATUS_LABELS[s]}`);
  lines.push(`Codes: ${codes.length ? counts.join(", ") : "none"}`);

  const order = { STORED: 0, PERMANENT: 1, PENDING: 2 };
  const rows = exportRows().sort(
    (a, b) => order[a.status] - order[b.status] || a.code.localeCompare(b.code),
  );

  for (const status of ["STORED", "PENDING", "PERMANENT"]) {
    const group = rows.filter((row) => row.status === status);
    if (!group.length) continue;
    rule(`${STATUS_LABELS[status]} CODES`);
    for (const row of group) {
      lines.push("");
      lines.push(`${row.code}  ${row.description || "No description available"}`);
      const where = [row.system, row.area && sentence(row.area)].filter(Boolean).join(", ");
      if (where) lines.push(`        ${where}${row.generic === false ? " (manufacturer-specific code)" : ""}`);

      if (row.freezeFrame) {
        lines.push("        When this code was set:");
        const width = Math.max(...row.freezeFrame.map((r) => r.name.length));
        for (const r of row.freezeFrame) lines.push(`          ${r.name.padEnd(width)}  ${r.value}`);
      }

      const e = row.explanation;
      if (e) {
        lines.push(`        Explanation (${e.from || "AI"}, check before replacing parts):`);
        wrap(e.summary, "          ");
        const severity = SEVERITY[e.severity];
        if (severity || e.drive_advice) wrap([severity, e.drive_advice].filter(Boolean).join(" "), "          ");
        if (e.likely_causes?.length) {
          lines.push("          Likely causes:");
          e.likely_causes.forEach((c, i) => wrap(`${c.cause}: ${c.detail}`, "            ", `${i + 1}. `));
        }
        if (e.checks?.length) {
          lines.push("          Check first:");
          e.checks.forEach((c, i) => wrap(c, "            ", `${i + 1}. `));
        }
        if (e.vehicle_notes?.trim()) wrap(`Notes: ${e.vehicle_notes}`, "          ");
      }
    }
  }

  lines.push("", "Made with OBDium.");
  return lines.join("\n") + "\n";
}

// Tauri 2 writes bytes; text is encoded as UTF-8.
const writeText = (path, text) => writeFile(path, new TextEncoder().encode(text));

export async function exportDtcs(autoSave) {
  // Saving after every scan (Settings) keeps the JSON log it always has.
  if (autoSave) {
    await writeText("./dtc_log.json", JSON.stringify(exportRows(), null, 2));
    return;
  }

  const path = await save({
    title: "Export trouble codes",
    defaultPath: "trouble_codes.txt",
    filters: [
      { name: "Report (text)", extensions: ["txt"] },
      { name: "JSON (for other tools)", extensions: ["json"] },
    ],
  });
  if (!path) return;

  const json = /\.json$/i.test(path);
  try {
    await writeText(path, json ? JSON.stringify(exportRows(), null, 2) : textReport());
    addNotification("Trouble codes", json ? "Saved the codes as JSON." : "Saved the trouble code report.");
  } catch (error) {
    addNotification("Trouble codes", `Could not save the file: ${error}`);
  }
}

exportButton.addEventListener("click", () => exportDtcs(false));

// ---------------------------------------------------- Settings: AI service

function showSettings() {
  const provider = currentProvider();
  providerHost.replaceChildren(providerDropdown(provider, chooseProvider));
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
      : provider.needsSignIn
        ? `${provider.name} is installed but not signed in. Press EXPLAIN on a trouble code to sign in.`
        : `${provider.name} isn't installed on this computer.`;
  }
  keyStatus.className = `ai-key-status${provider.ready ? " ok" : ""}`;
}

function showAiStatus(status) {
  providers = status.providers || [];
  const wasSigningIn = signingIn !== null;
  signingIn = null;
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
    errors.set(
      code,
      status.error || (wasSigningIn ? "Sign-in didn't finish. Try again." : "The key couldn't be saved."),
    );
  }
  render();
}

listen("ai-status", (event) => showAiStatus(event.payload));

// "Hide AI features" in Settings was switched.
window.addEventListener("ai-hidden", render);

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
