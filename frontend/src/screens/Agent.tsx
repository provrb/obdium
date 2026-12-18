// Agent (MCP) screen: start the server, switch agents on or off, and watch
// what a connected agent does with the vehicle.

import { useLayoutEffect, useRef, useState } from "react";
import { Switch } from "../components/Switch";
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import {
  agent,
  clearActivity,
  serverUrl,
  setAllowSpaces,
  setAllowWrites,
  setClient,
  startServer,
  stopServer,
  type Activity,
  type McpClient,
} from "../state/agent";
import { Screen } from "./Screen";

export function Agent() {
  const s = useStore(agent, (state) => state);

  return (
    <Screen id="agent">
      <div className="screen-label">Agent access (MCP)</div>
      <div className="connection-details" id="agent-status-line">
        {s.statusLine}
      </div>

      <div className="agent-panes">
        <div className="agent-setup fades" ref={scrollFade}>
          <div className="agent-heading">SERVER</div>
          {/* The server and what agents may do, as rows like the agents
              below: a name, a note, and the control on the right. */}
          <div className="agent-clients agent-server">
            <div className={"agent-client" + (s.running ? " connected" : "")}>
              <span className="agent-client-dot"></span>
              <span className="agent-client-name">MCP server</span>
              <span className="agent-client-note">
                {s.starting ? "STARTING..." : s.stopping ? "STOPPING..." : s.running ? "RUNNING" : "STOPPED"}
              </span>
              {s.running ? (
                <button className="agent-small-btn" id="agent-stop" disabled={s.stopping} onClick={stopServer}>
                  Stop server
                </button>
              ) : (
                <button className="agent-small-btn" id="agent-start" disabled={s.starting} onClick={startServer}>
                  Start server
                </button>
              )}
            </div>
            <div className="agent-client agent-permission">
              <span className="agent-client-dot" style={{ visibility: "hidden" }}></span>
              <span className="agent-client-text">
                <span className="agent-client-name">Let agents edit Spaces</span>
                <span className="agent-client-hint">
                  {s.allowSpaces ? "ON. AGENTS CAN MAKE, CHANGE AND DELETE SPACES." : "OFF. AGENTS CAN ONLY LOOK AT THEM."}
                </span>
              </span>
              <Switch id="agent-allow-spaces" ariaLabel="Let agents edit Spaces" checked={s.allowSpaces} onChange={setAllowSpaces} />
            </div>
            <div className="agent-client agent-permission">
              <span className="agent-client-dot" style={{ visibility: "hidden" }}></span>
              <span className="agent-client-text">
                <span className="agent-client-name">Let agents control the car</span>
                <span className="agent-client-hint">
                  {s.allowWrites
                    ? "ON. AGENTS CAN CLEAR CODES AND SEND RAW COMMANDS TO YOUR CAR."
                    : "OFF. AGENTS CAN ONLY READ FROM IT."}
                </span>
              </span>
              <Switch id="agent-allow-writes" ariaLabel="Let agents control the car" checked={s.allowWrites} onChange={setAllowWrites} />
            </div>
          </div>

          <div className="agent-heading">AGENTS</div>
          <div className="agent-clients" id="agent-clients">
            {s.clients.map((client) => (
              <ClientRow key={client.id} client={client} busy={s.pendingClient?.id === client.id} pendingEnabled={s.pendingClient?.enabled} />
            ))}
            {/* Agents OBDium cannot set up itself just need the server address. */}
            {s.clients.length > 0 && <OtherAgentRow />}
          </div>
        </div>

        <ActivityFeed activity={s.activity} />
      </div>
    </Screen>
  );
}

function ClientRow({ client, busy, pendingEnabled }: { client: McpClient; busy: boolean; pendingEnabled?: boolean }) {
  // An app that was never run on this computer cannot be connected, but an
  // entry left behind in its settings can still be removed.
  const missing = !client.detected && !client.enabled;

  let note = "";
  if (busy) note = "WORKING...";
  else if (missing) note = "NOT INSTALLED";
  else if (client.enabled) note = "CONNECTED";

  const classes = ["agent-client"];
  if (client.enabled) classes.push("connected");
  if (missing) classes.push("missing");

  return (
    <div className={classes.join(" ")}>
      <span className="agent-client-dot"></span>
      <span className="agent-client-name">{client.name}</span>
      <span className="agent-client-note">{note}</span>
      {/* While busy the switch keeps the position the user just put it in. */}
      <Switch
        ariaLabel={client.name}
        checked={busy ? Boolean(pendingEnabled) : client.enabled}
        disabled={busy || missing}
        onChange={(enabled) => setClient(client.id, enabled)}
      />
    </div>
  );
}

function OtherAgentRow() {
  const [label, setLabel] = useState("Copy URL");

  return (
    <div className="agent-client">
      <span className="agent-client-dot"></span>
      <span className="agent-client-name">Any other agent</span>
      <span className="agent-client-note"></span>
      <button
        className="agent-small-btn"
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(serverUrl());
            setLabel("Copied");
          } catch {
            setLabel("Copy failed");
          }
          setTimeout(() => setLabel("Copy URL"), 1200);
        }}
      >
        {label}
      </button>
    </div>
  );
}

function formatTime(timestampMs: number) {
  return new Date(timestampMs).toLocaleTimeString([], { hour12: false });
}

function formatArguments(args: unknown) {
  if (args === null || args === undefined) return "";
  if (typeof args === "object" && Object.keys(args).length === 0) return "";
  return JSON.stringify(args);
}

function ActivityFeed({ activity }: { activity: Map<string | number, Activity> }) {
  const list = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  const count = activity.size;

  // Keep the view pinned to the newest entry unless the user scrolled up.
  const atBottom = () => {
    const el = list.current;
    return !el || el.scrollHeight - el.scrollTop - el.clientHeight < 40;
  };

  useLayoutEffect(() => {
    if (pinned.current && list.current) list.current.scrollTop = list.current.scrollHeight;
  }, [count]);

  return (
    <div className="agent-feed">
      <div className="agent-feed-header">
        <div className="agent-heading">ACTIVITY</div>
        <button className="agent-small-btn" id="agent-clear" onClick={clearActivity}>
          Clear
        </button>
      </div>
      <div className="agent-activity" id="agent-activity" ref={list} onScroll={() => (pinned.current = atBottom())}>
        <div className="agent-empty" id="agent-empty" style={count > 0 ? { display: "none" } : undefined}>
          NO ACTIVITY. EVERY REQUEST AN AGENT MAKES IS LISTED HERE.
        </div>
        {[...activity.values()].map((entry) => (
          <ActivityEntry key={entry.id} activity={entry} />
        ))}
      </div>
    </div>
  );
}

function ActivityEntry({ activity }: { activity: Activity }) {
  const [expanded, setExpanded] = useState(false);
  const finished = activity.phase === "finished";

  const classes = ["agent-entry"];
  if (expanded) classes.push("expanded");
  if (finished && activity.ok === true) classes.push("ok");
  if (finished && activity.ok === false) classes.push("failed");

  let state: string;
  if (!finished) state = "RUNNING";
  else if (activity.ok) state = `OK ${activity.durationMs} MS`;
  else state = `FAILED ${activity.durationMs} MS`;

  const args = formatArguments(activity.arguments);
  const lines: string[] = [];
  if (activity.client) lines.push(`agent: ${activity.client}`);
  if (args) lines.push(`arguments: ${args}`);
  if (finished) lines.push("", activity.result || "(empty result)");

  return (
    <div className={classes.join(" ")}>
      <div className="agent-entry-summary" onClick={() => setExpanded((open) => !open)}>
        <span className="agent-entry-time">{formatTime(activity.timestampMs)}</span>
        <span className="agent-entry-tool">{activity.tool}</span>
        <span className="agent-entry-args">{args}</span>
        <span className="agent-entry-state">{state}</span>
      </div>
      <div className="agent-entry-detail">{lines.join("\n")}</div>
    </div>
  );
}
