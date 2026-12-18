// The MCP server that lets AI agents read the vehicle: its status, the
// agents OBDium can set up, and what connected agents have done.

import { createStore } from "../lib/store";
import { emit, listen } from "../tauri";

const MAX_ENTRIES = 200;

export interface McpClient {
  id: string;
  name: string;
  enabled: boolean;
  detected: boolean;
}

interface McpStatus {
  running: boolean;
  url?: string;
  port?: number;
  allowWrites: boolean;
  allowSpaces: boolean;
  clients?: McpClient[];
  error?: string | null;
}

export interface Activity {
  id: string | number;
  phase: "started" | "finished";
  tool: string;
  arguments?: unknown;
  client?: string | null;
  ok?: boolean;
  durationMs?: number;
  result?: string;
  timestampMs: number;
}

export const agent = createStore({
  statusReceived: false,
  running: false,
  runningUrl: null as string | null,
  allowWrites: false,
  allowSpaces: false,
  clients: [] as McpClient[],
  statusLine: "SERVER STOPPED",
  /** START SERVER is disabled while starting. */
  starting: false,
  stopping: false,
  // The agent the backend is currently connecting or disconnecting, and the
  // state it should end up in.
  pendingClient: null as { id: string; enabled: boolean } | null,
  /** By tool call id, oldest first, so "finished" updates its "started" row. */
  activity: new Map<string | number, Activity>(),
});

// The address the server uses unless that port is taken, in which case the
// backend picks a free one and reports it in its status.
const DEFAULT_URL = "http://127.0.0.1:8765/mcp";

/** The URL an agent should use: the live one while running, otherwise the usual one. */
export const serverUrl = () => agent.get().runningUrl ?? DEFAULT_URL;

// The backend chooses the port, so starting needs nothing from the user.
export function startServer() {
  agent.set({ starting: true, statusLine: "STARTING SERVER..." });
  emit("mcp-start", { allowWrites: agent.get().allowWrites, allowSpaces: agent.get().allowSpaces });
}

export function stopServer() {
  agent.set({ stopping: true });
  emit("mcp-stop");
}

export function setAllowWrites(allowWrites: boolean) {
  agent.set({ allowWrites });
  emit("mcp-set-allow-writes", allowWrites);
}

export function setAllowSpaces(allowSpaces: boolean) {
  agent.set({ allowSpaces });
  emit("mcp-set-allow-spaces", allowSpaces);
}

// Flipping the switch does the whole job: the backend writes OBDium into (or
// removes it from) that agent's own settings, and starts the server first if
// it is not running so the agent has something to talk to.
export function setClient(id: string, enabled: boolean) {
  agent.set({ pendingClient: { id, enabled } });
  emit("mcp-set-client", { client: id, enabled });
}

export function clearActivity() {
  agent.set({ activity: new Map() });
}

listen<McpStatus>("mcp-status", (status) => {
  const clients = status.clients ?? [];
  let pendingClient = agent.get().pendingClient;

  // A connect click can produce two statuses (server started, then agent
  // set up); keep the row busy until the agent itself has changed or failed.
  let justConnected: McpClient | null = null;
  if (pendingClient) {
    const pending = clients.find((client) => client.id === pendingClient!.id);
    if (status.error || !pending || pending.enabled === pendingClient.enabled) {
      if (!status.error && pending?.enabled) justConnected = pending;
      pendingClient = null;
    }
  }

  const connected = clients.filter((client) => client.enabled).length;
  const agents = `${connected} AGENT${connected === 1 ? "" : "S"} CONNECTED`;

  let statusLine: string;
  if (status.error) statusLine = status.error.toUpperCase();
  // Most agents only read their settings when they start.
  else if (justConnected) statusLine = `${justConnected.name} CONNECTED | RESTART IT SO IT PICKS UP OBDIUM`;
  else if (status.running) statusLine = `SERVER RUNNING ON PORT ${status.port} | ${agents}`;
  else statusLine = `SERVER STOPPED | ${agents}`;

  agent.set({
    statusReceived: true,
    running: status.running,
    runningUrl: status.running ? (status.url ?? null) : null,
    allowWrites: status.allowWrites,
    allowSpaces: status.allowSpaces,
    starting: false,
    stopping: false,
    pendingClient,
    statusLine,
    // Agents stay listed once seen, as before; a status only updates them.
    clients: mergeClients(agent.get().clients, clients),
  });
});

function mergeClients(known: McpClient[], latest: McpClient[]): McpClient[] {
  const merged = known.map((client) => latest.find((c) => c.id === client.id) ?? client);
  for (const client of latest) {
    if (!known.some((c) => c.id === client.id)) merged.push(client);
  }
  return merged;
}

listen<Activity>("mcp-activity", (activity) => {
  const next = new Map(agent.get().activity);
  next.set(activity.id, activity);
  if (next.size > MAX_ENTRIES) next.delete(next.keys().next().value!);
  agent.set({ activity: next });
});

// The backend starts listening a moment after the page loads, so keep asking
// for the first status (which carries the agent list) until it answers.
const statusPoll = setInterval(() => {
  if (agent.get().statusReceived) {
    clearInterval(statusPoll);
    return;
  }
  emit("get-mcp-status");
}, 500);
