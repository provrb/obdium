// Stands in for the Rust backend in the design prototype. It answers the
// same events with made-up data (see data.ts), so the real screens run in a
// plain browser. Nothing here talks to an adapter or a vehicle.

import type { Bridge } from "../../src/tauri";
import {
  AI_STATUS,
  DTCS,
  FREEZE_FRAME,
  MCP_STATUS,
  PID_INDEX,
  READINESS,
  READINGS,
  SERIAL_PORTS,
  VEHICLE,
  VIN_DECODED,
} from "./data";

/** How the prototype starts: picked in the viewer (prototype/index.html). */
export type LinkState = "not-connected" | "adapter-only" | "connected" | "demo";

const listeners = new Map<string, Set<(payload: unknown) => void>>();

function send(event: string, payload: unknown, delay = 0) {
  setTimeout(() => listeners.get(event)?.forEach((handler) => handler(payload)), delay);
}

let link: LinkState = "not-connected";
let ticker: number | null = null;
let atrvTicker: number | null = null;
let ticks = 0;
let codes = DTCS.slice();

function connectionStatus(message: string) {
  const connected = link !== "not-connected";
  return {
    connected,
    vehicleResponding: link !== "adapter-only",
    serialPort: link === "demo" ? "DEMO MODE" : "COM3",
    baudRate: link === "demo" ? 0 : 38400,
    protocol: 0,
    message,
  };
}

function startReadings() {
  stopReadings();
  if (link === "adapter-only" || link === "not-connected") return;
  const tick = () => {
    ticks++;
    for (const reading of READINGS) {
      // Fuel level is read every sixth cycle, as a slow reading would be.
      if (reading.name === "Fuel Tank Level" && ticks % 6 !== 1) continue;
      const next = reading.value + (Math.random() - 0.5) * 2 * reading.spread;
      reading.value = Math.min(reading.max, Math.max(reading.min, next));
      const factor = 10 ** reading.decimals;
      send("update-card", { name: reading.name, unit: reading.unit, value: Math.round(reading.value * factor) / factor });
    }
  };
  tick();
  ticker = window.setInterval(tick, 1000);
}

// The adapter's own supply voltage (ATRV), twice a second. Only from a real
// adapter: the demo recording has none. Prototype-only event; the real
// backend sends this once the acquisition engine exists.
function startAdapterVoltage() {
  if (atrvTicker !== null) clearInterval(atrvTicker);
  atrvTicker = null;
  if (link !== "connected" && link !== "adapter-only") return;
  // Charging at idle with the engine running; resting when only the adapter answers.
  const base = link === "connected" ? 14.1 : 12.4;
  atrvTicker = window.setInterval(() => {
    const volts = Math.round((base + (Math.random() - 0.5) * 0.12) * 10) / 10;
    send("prototype-adapter-voltage", { volts });
  }, 500);
}

function stopReadings() {
  if (ticker !== null) clearInterval(ticker);
  ticker = null;
}

function enter(state: LinkState, message: string) {
  link = state;
  send("connection-status", connectionStatus(message));
  if (state === "connected" || state === "demo") send("vehicle-details", VEHICLE, 300);
  startReadings();
  startAdapterVoltage();
}

const handlers: Record<string, (payload: unknown) => void> = {
  "get-serial-ports": () => send("update-serial-ports", SERIAL_PORTS, 200),
  "get-connection-status": () => {
    if (link !== "not-connected") enter(link, "Prototype: example connection");
  },
  "connect-elm": (payload) => {
    const port = (payload as { serialPort?: string })?.serialPort;
    send("connection-status", { ...connectionStatus(""), connected: false }, 0);
    setTimeout(() => enter(port === "DEMO MODE" ? "demo" : "connected", `Connected to port ${port} (prototype)`), 600);
  },
  "disconnect-elm": () => {
    link = "not-connected";
    stopReadings();
    startAdapterVoltage();
    send("connection-status", connectionStatus("Disconnected (prototype)"));
  },
  "get-pids": () => send("update-pids", PID_INDEX, 300),
  "get-readiness-tests": () => send("update-readiness-tests", READINESS, 300),
  "get-dtcs": () => {
    send("freeze-frame", FREEZE_FRAME, 600);
    send("update-dtcs", codes, 700);
  },
  "clear-dtcs": () => {
    codes = [];
  },
  "decode-vin": () => send("decode-vin-result", VIN_DECODED, 300),
  "terminal-command": () => send("update-command-output", "Prototype: no adapter, nothing was sent", 200),
  "get-mcp-status": () => send("mcp-status", MCP_STATUS, 100),
  "get-ai-status": () => send("ai-status", AI_STATUS, 100),
};

export function createMockBridge(start: LinkState): Bridge {
  link = start;
  return {
    async emit(event, payload) {
      handlers[event]?.(payload);
    },
    async listen(event, handler) {
      let set = listeners.get(event);
      if (!set) listeners.set(event, (set = new Set()));
      set.add(handler as (payload: unknown) => void);
      return () => set!.delete(handler as (payload: unknown) => void);
    },
    async save() {
      // No files in the prototype.
      return null;
    },
    async writeFile() {},
    async open(url) {
      window.open(url, "_blank", "noopener");
    },
    async invoke(command) {
      // The prototype keeps its Spaces in memory (prototype/shell/library.ts)
      // and doesn't call the backend's Space commands.
      throw { code: "unavailable", message: `${command}: not in the prototype` };
    },
  };
}
