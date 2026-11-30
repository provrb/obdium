// Agent (MCP) screen: start the server, switch agents on or off, and watch
// what a connected agent does with the vehicle.

const { listen, emit } = window.__TAURI__.event;

const MAX_ENTRIES = 200;

const statusLine = document.getElementById("agent-status-line");
const startButton = document.getElementById("agent-start");
const stopButton = document.getElementById("agent-stop");
const allowWrites = document.getElementById("agent-allow-writes");
const clientList = document.getElementById("agent-clients");
const activityList = document.getElementById("agent-activity");
const emptyLabel = document.getElementById("agent-empty");
const clearButton = document.getElementById("agent-clear");
const badge = document.getElementById("agent-badge");

let running = false;
let runningUrl = null;
let statusReceived = false;

// Rows in the agent list by agent id: { row, name, note, toggle, client }.
const clientRows = new Map();

// The agent the backend is currently connecting or disconnecting, and the
// state it should end up in: { id, enabled }.
let pendingClient = null;

// Activity entries by tool call id, so the "finished" event can update the
// row its "started" event created.
const entries = new Map();

// The address the server uses unless that port is taken, in which case the
// backend picks a free one and reports it in its status.
const DEFAULT_URL = "http://127.0.0.1:8765/mcp";

// The URL an agent should use: the live one while running, otherwise the
// one the server will normally get.
function serverUrl() {
  return runningUrl ?? DEFAULT_URL;
}

// The backend chooses the port, so starting needs nothing from the user.
function startServer() {
  startButton.disabled = true;
  statusLine.textContent = "STARTING SERVER...";
  emit("mcp-start", { allowWrites: allowWrites.checked });
}

function createRow() {
  const row = document.createElement("div");
  row.className = "agent-client";

  const dot = document.createElement("span");
  dot.className = "agent-client-dot";

  const name = document.createElement("span");
  name.className = "agent-client-name";

  const note = document.createElement("span");
  note.className = "agent-client-note";

  row.append(dot, name, note);
  clientList.appendChild(row);
  return { row, name, note, toggle: null, client: null };
}

// Same switch as the Preferences screen, without a label of its own.
function createSwitch() {
  const wrapper = document.createElement("label");
  wrapper.className = "switch";

  const input = document.createElement("input");
  input.type = "checkbox";

  const slider = document.createElement("span");
  slider.className = "slider";

  wrapper.append(input, slider);
  return { wrapper, input };
}

// Flipping the switch does the whole job: the backend writes OBDium into (or
// removes it from) that agent's own settings, and starts the server first if
// it is not running so the agent has something to talk to.
function toggleClient(parts) {
  const client = parts.client;
  const connect = parts.toggle.checked;

  pendingClient = { id: client.id, enabled: connect };
  showRow(parts);
  emit("mcp-set-client", { client: client.id, enabled: connect });
}

function showRow(parts) {
  const client = parts.client;
  const busy = pendingClient?.id === client.id;
  // An app that was never run on this computer cannot be connected, but an
  // entry left behind in its settings can still be removed.
  const missing = !client.detected && !client.enabled;

  parts.row.classList.toggle("connected", client.enabled);
  parts.row.classList.toggle("missing", missing);
  parts.name.textContent = client.name;

  if (busy) {
    parts.note.textContent = "WORKING...";
  } else if (missing) {
    parts.note.textContent = "NOT INSTALLED";
  } else {
    parts.note.textContent = client.enabled ? "CONNECTED" : "";
  }

  // While busy the switch keeps the position the user just put it in.
  if (!busy) parts.toggle.checked = client.enabled;
  parts.toggle.disabled = busy || missing;
}

function showClients(clients) {
  clients.forEach((client) => {
    let parts = clientRows.get(client.id);
    if (!parts) {
      parts = createRow();
      const { wrapper, input } = createSwitch();
      parts.row.appendChild(wrapper);
      parts.toggle = input;
      input.addEventListener("change", () => toggleClient(parts));
      clientRows.set(client.id, parts);
    }

    parts.client = client;
    showRow(parts);
  });

  // Agents OBDium cannot set up itself just need the server address.
  if (!clientRows.has("other") && clients.length > 0) {
    const parts = createRow();
    parts.name.textContent = "ANY OTHER AGENT";

    const button = document.createElement("button");
    button.className = "agent-small-btn";
    button.textContent = "COPY URL";
    button.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(serverUrl());
        button.textContent = "COPIED";
      } catch {
        button.textContent = "COPY FAILED";
      }
      setTimeout(() => (button.textContent = "COPY URL"), 1200);
    });

    parts.row.appendChild(button);
    clientRows.set("other", parts);
  }
}

function showStatus(status) {
  statusReceived = true;
  running = status.running;
  runningUrl = running ? status.url : null;

  startButton.disabled = running;
  stopButton.disabled = !running;
  badge.classList.toggle("running", running);
  allowWrites.checked = status.allowWrites;

  const clients = status.clients ?? [];

  // A connect click can produce two statuses (server started, then agent
  // set up); keep the row busy until the agent itself has changed or failed.
  let justConnected = null;
  if (pendingClient) {
    const pending = clients.find((client) => client.id === pendingClient.id);
    if (status.error || !pending || pending.enabled === pendingClient.enabled) {
      if (!status.error && pending?.enabled) justConnected = pending;
      pendingClient = null;
    }
  }

  const connected = clients.filter((client) => client.enabled).length;
  const agents = `${connected} AGENT${connected === 1 ? "" : "S"} CONNECTED`;

  if (status.error) {
    statusLine.textContent = status.error.toUpperCase();
  } else if (justConnected) {
    // Most agents only read their settings when they start.
    statusLine.textContent = `${justConnected.name} CONNECTED | RESTART IT SO IT PICKS UP OBDIUM`;
  } else if (running) {
    statusLine.textContent = `SERVER RUNNING ON PORT ${status.port} | ${agents}`;
  } else {
    statusLine.textContent = `SERVER STOPPED | ${agents}`;
  }

  showClients(clients);
}

function formatTime(timestampMs) {
  return new Date(timestampMs).toLocaleTimeString([], { hour12: false });
}

function formatArguments(args) {
  if (args === null || args === undefined) return "";
  if (typeof args === "object" && Object.keys(args).length === 0) return "";
  return JSON.stringify(args);
}

function createEntry(activity) {
  const entry = document.createElement("div");
  entry.className = "agent-entry";

  const summary = document.createElement("div");
  summary.className = "agent-entry-summary";

  const time = document.createElement("span");
  time.className = "agent-entry-time";
  time.textContent = formatTime(activity.timestampMs);

  const tool = document.createElement("span");
  tool.className = "agent-entry-tool";
  tool.textContent = activity.tool;

  const args = document.createElement("span");
  args.className = "agent-entry-args";
  args.textContent = formatArguments(activity.arguments);

  const state = document.createElement("span");
  state.className = "agent-entry-state";

  const detail = document.createElement("div");
  detail.className = "agent-entry-detail";

  summary.append(time, tool, args, state);
  entry.append(summary, detail);

  summary.addEventListener("click", () => {
    entry.classList.toggle("expanded");
  });

  return { entry, state, detail };
}

function updateEntry(parts, activity) {
  const finished = activity.phase === "finished";

  parts.entry.classList.toggle("ok", finished && activity.ok === true);
  parts.entry.classList.toggle("failed", finished && activity.ok === false);

  if (!finished) {
    parts.state.textContent = "RUNNING";
  } else if (activity.ok) {
    parts.state.textContent = `OK ${activity.durationMs} MS`;
  } else {
    parts.state.textContent = `FAILED ${activity.durationMs} MS`;
  }

  const lines = [];
  if (activity.client) lines.push(`agent: ${activity.client}`);
  const args = formatArguments(activity.arguments);
  if (args) lines.push(`arguments: ${args}`);
  if (finished) lines.push("", activity.result || "(empty result)");
  parts.detail.textContent = lines.join("\n");
}

function addActivity(activity) {
  let parts = entries.get(activity.id);

  if (!parts) {
    // Keep the view pinned to the newest entry unless the user scrolled up.
    const pinned =
      activityList.scrollHeight -
        activityList.scrollTop -
        activityList.clientHeight <
      40;

    parts = createEntry(activity);
    entries.set(activity.id, parts);
    emptyLabel.style.display = "none";
    activityList.appendChild(parts.entry);

    if (entries.size > MAX_ENTRIES) {
      const [oldestId, oldest] = entries.entries().next().value;
      oldest.entry.remove();
      entries.delete(oldestId);
    }

    updateEntry(parts, activity);
    if (pinned) activityList.scrollTop = activityList.scrollHeight;
    return;
  }

  updateEntry(parts, activity);
}

startButton.addEventListener("click", startServer);

stopButton.addEventListener("click", () => {
  stopButton.disabled = true;
  emit("mcp-stop");
});

allowWrites.addEventListener("change", () => {
  emit("mcp-set-allow-writes", allowWrites.checked);
});

clearButton.addEventListener("click", () => {
  entries.forEach((parts) => parts.entry.remove());
  entries.clear();
  emptyLabel.style.display = "";
});

listen("mcp-status", (event) => showStatus(event.payload));
listen("mcp-activity", (event) => addActivity(event.payload));

// The backend starts listening a moment after the page loads, so keep asking
// for the first status (which carries the agent list) until it answers.
const statusPoll = setInterval(() => {
  if (statusReceived) {
    clearInterval(statusPoll);
    return;
  }
  emit("get-mcp-status");
}, 500);
