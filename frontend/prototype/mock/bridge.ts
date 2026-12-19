// Stands in for the Rust backend in the design prototype. It answers the
// same events with made-up data (see data.ts), so the real screens run in a
// plain browser. Nothing here talks to an adapter or a vehicle.

import type { AppWindow, Bridge } from "../../src/tauri";
import {
  AI_STATUS,
  DTCS,
  FREEZE_FRAME,
  MCP_STATUS,
  PID_INDEX,
  READINESS,
  MAKER_READINGS,
  MONITOR_TESTS,
  READINGS,
  SERIAL_PORTS,
  VEHICLE,
  VIN_DECODED,
} from "./data";
import { sourceForLegacy } from "../space/sources";
import { createMockRecordings } from "./recordings";
import { createMockSpaces } from "./spaces";

/** How the prototype starts: picked in the viewer (prototype/index.html). */
export type LinkState = "not-connected" | "adapter-only" | "connected" | "demo";

const listeners = new Map<string, Set<(payload: unknown) => void>>();

const recordings = createMockRecordings();

function send(event: string, payload: unknown, delay = 0) {
  if (event === "update-card") recordings.card(payload as Parameters<typeof recordings.card>[0]);
  setTimeout(() => listeners.get(event)?.forEach((handler) => handler(payload)), delay);
}

let link: LinkState = "not-connected";
let ticker: number | null = null;
let atrvTicker: number | null = null;
let ticks = 0;
let codes = DTCS.slice();
let checking = false;
let makerWanted = new Set<string>();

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
    for (const { reading, value } of MAKER_READINGS) {
      if (!makerWanted.has(reading.id)) continue;
      const card = { source: reading.id, name: reading.name };
      if (value === null) send("update-card", { ...card, unit: "NO DATA", value: 0 });
      else send("update-card", { ...card, unit: reading.unit, value, text: reading.states?.[value] });
    }
    for (const reading of READINGS) {
      // Fuel level is read every sixth cycle, as a slow reading would be.
      if (reading.name === "Fuel Tank Level" && ticks % 6 !== 1) continue;
      const next = reading.value + (Math.random() - 0.5) * 2 * reading.spread;
      reading.value = Math.min(reading.max, Math.max(reading.min, next));
      const factor = 10 ** reading.decimals;
      send("update-card", { source: sourceForLegacy(reading.name)?.id, name: reading.name, unit: reading.unit, value: Math.round(reading.value * factor) / factor });
    }
  };
  tick();
  ticker = window.setInterval(tick, 1000);
}

// The adapter's own supply voltage (ATRV), twice a second. Only from a real
// adapter: the demo recording has none. Use the same card event as the desktop app.
function startAdapterVoltage() {
  if (atrvTicker !== null) clearInterval(atrvTicker);
  atrvTicker = null;
  if (link !== "connected" && link !== "adapter-only") return;
  // Charging at idle with the engine running; resting when only the adapter answers.
  const base = link === "connected" ? 14.1 : 12.4;
  atrvTicker = window.setInterval(() => {
    const volts = Math.round((base + (Math.random() - 0.5) * 0.12) * 10) / 10;
    send("update-card", { name: "Adapter supply voltage", value: volts, unit: "V" });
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
    const recording = recordings.finish();
    if (recording) send("recording-ended", { recording, why: "disconnected" }, 50);
    stopReadings();
    startAdapterVoltage();
    send("connection-status", connectionStatus("Disconnected (prototype)"));
  },
  "get-pids": () => send("update-pids", PID_INDEX, 300),
  "get-readiness-tests": () => send("update-readiness-tests", READINESS, 300),
  "get-monitor-tests": () => send("update-monitor-tests", link === "demo" ? [] : MONITOR_TESTS, 1200),
  "get-maker-cars": () =>
    send("update-maker-cars", [{ make: "Toyota", models: ["Camry", "Corolla", "Tacoma"] }, { make: "Volkswagen", models: ["Golf", "Golf R", "Passat"] }], 200),
  "get-maker-readings": (payload) => {
    const car = payload as { make: string; model: string; year: number | null };
    const readings = /volkswagen/i.test(car.make) ? MAKER_READINGS.map((entry) => entry.reading) : [];
    send("update-maker-readings", readings.length ? { ...car, make: "Volkswagen", readings } : null, 200);
  },
  "check-maker-readings": () => {
    checking = true;
    const total = MAKER_READINGS.length;
    MAKER_READINGS.forEach(({ reading, value }, i) =>
      setTimeout(() => {
        if (!checking) return;
        const answers = value === null ? [] : [{ id: reading.id, value: { value, unit: reading.unit, text: reading.states?.[value] ?? null } }];
        send("maker-check", { done: i + 1, total, answers, finished: false, stopped: false, problem: null }, 0);
        if (i + 1 === total) send("maker-check", { done: total, total, answers: [], finished: true, stopped: false, problem: null, computers: { answered: 2, refused: 1, silent: 3 } }, 50);
      }, 400 * (i + 1)),
    );
  },
  "stop-maker-check": () => {
    checking = false;
    send("maker-check", { done: 0, total: 1, answers: [], finished: true, stopped: true, problem: null }, 50);
  },
  demand: (payload) => {
    const { sources = [], all = false, maker = [] } = payload as { sources?: string[]; all?: boolean; maker?: string[] };
    makerWanted = new Set([...sources, ...(all ? maker : [])]);
  },
  "get-dtcs": () => {
    send("freeze-frame", FREEZE_FRAME, 600);
    send("update-dtcs", codes, 700);
  },
  "clear-dtcs": () => {
    if (link === "demo") return send("clear-dtcs-result", "demoMode", 400);
    codes = [];
    send("clear-dtcs-result", null, 800);
  },
  "decode-vin": () => send("decode-vin-result", VIN_DECODED, 300),
  "terminal-command": () => send("update-command-output", "Prototype: no adapter, nothing was sent", 200),
  "get-mcp-status": () => send("mcp-status", MCP_STATUS, 100),
  "get-ai-status": () => send("ai-status", AI_STATUS, 100),
};

/** A browser tab can't be minimized or closed from here. Maximize only
 *  flips the button, so both of its icons can be seen. */
function mockWindow(): AppWindow {
  let maximized = false;
  const handlers = new Set<(maximized: boolean) => void>();
  return {
    minimize: () => console.info("prototype: minimize"),
    close: () => console.info("prototype: close"),
    toggleMaximize() {
      maximized = !maximized;
      handlers.forEach((handler) => handler(maximized));
    },
    onMaximized(handler) {
      handlers.add(handler);
      handler(maximized);
      return () => handlers.delete(handler);
    },
  };
}

export function createMockBridge(start: LinkState, spaceCount: number): Bridge {
  const spaces = createMockSpaces(spaceCount);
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
    window: mockWindow(),
    async invoke<T>(command: string, args?: Record<string, unknown>) {
      // Nothing is written in the prototype, so there are no logs to delete.
      if (command === "set_delete_logs_on_exit" || command === "show_in_folder") return undefined as T;
      if (command === "look_up_codes") {
        const query = String(args?.query ?? "").toUpperCase();
        return DTCS.filter((code) => code.name.startsWith(query) || code.description.toUpperCase().includes(query)) as T;
      }
      const recorded = await recordings.invoke(command, args, link === "demo");
      if (recorded) return recorded.value as T;
      return spaces<T>(command, args);
    },
  };
}
