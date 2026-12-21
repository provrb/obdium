// The ELM327 connection: what the header and Connect screen show, the
// choices on the Connect screen, and what happens when the backend reports a
// connection or disconnection (connection-status).

import { createStore } from "../lib/store";
import { emit, listen, sleep } from "../tauri";
import { endNotice, notifications, notify } from "./notifications";
import { settings, updateSettings } from "./settings";
import { showScreen, ui } from "./ui";

export const PROTOCOLS: { value: string; label: string }[] = [
  { value: "0", label: "Automatic" },
  { value: "1", label: "SAE J1850 PWM @41.6k" },
  { value: "2", label: "SAE J1850 VPW @10.4k" },
  { value: "3", label: "ISO 9141-2 (5 baud init)" },
  { value: "4", label: "ISO 14230-4 KWP (5 baud init)" },
  { value: "5", label: "ISO 14230-4 KWP (fast init)" },
  { value: "6", label: "ISO 15765-4 CAN (11 bit ID @500k)" },
  { value: "7", label: "ISO 15765-4 CAN (29 bit ID @500k)" },
  { value: "8", label: "ISO 15765-4 CAN (11 bit ID @250k)" },
  { value: "9", label: "ISO 15765-4 CAN (29 bit ID @250k)" },
];

/** The port name that replays the recorded example data. */
export const DEMO_PORT = "DEMO MODE";

/** "serial" is USB, or Bluetooth paired as a COM port. */
export type AdapterKind = "serial" | "wifi" | "bluetooth";

/** What kind of adapter an address (or something typed) leads to. Follows
 * `Address::parse` in backend/src/link/mod.rs. */
export function adapterKind(port: string): AdapterKind {
  if (port.startsWith("ble:")) return "bluetooth";
  if (port.startsWith("wifi:") || /^\d{1,3}(\.\d{1,3}){3}(:\d+)?$/.test(port.trim())) return "wifi";
  return "serial";
}

/** An address the way a person would say it. */
export function portLabel(port: string): string {
  if (port === DEMO_PORT) return "Demo mode";
  switch (adapterKind(port)) {
    case "wifi":
      return `Wi-Fi ${port.replace(/^wifi:/, "").replace(/:35000$/, "")}`;
    case "bluetooth":
      return connection.get().ports?.ports.find((p) => p.name === port)?.label || "Bluetooth adapter";
    default:
      return port;
  }
}

export const BAUD_RATES = ["38400", "115200", "9600", "57600", "230400", "4800"];

export interface SerialPortCandidate {
  name: string;
  kind: AdapterKind;
  /** The name a Bluetooth LE device gives itself. */
  label: string | null;
  baudRate: number | null;
  isElm: boolean;
}

export interface SerialPortList {
  ports: SerialPortCandidate[];
  scanning: boolean;
  checked: boolean;
}

interface ConnectionStatus {
  connected: boolean;
  serialPort?: string;
  baudRate?: number | string;
  protocol?: number | string;
  message?: string;
  vehicleResponding?: boolean;
  /** Why the vehicle isn't answering, from what the adapter said. */
  reason?: string | null;
}

export const connection = createStore({
  connected: false,
  /** CONNECT is disabled while an attempt is in progress or connected. */
  connectDisabled: false,
  headerLabel: "ELM327 NOT CONNECTED",
  headerIcon: "/assets/icons/not-connected.png",
  vehicleQuiet: false,
  details: "Not connected",
  /** The last attempt failed, and `details` says why. */
  failed: false,
  demo: false,
  /** Recording and replaying responses only works with a real adapter. */
  recordReplayEnabled: false,

  protocol: "0",
  /** Empty until a port is picked, or an adapter answers the port check. */
  serialPort: "",
  baudRate: "38400",
  ports: null as SerialPortList | null,
  refreshingPorts: false,
});

export const isConnected = () => connection.get().connected;

/** Whether the connection is ending because the user said so. */
let leaving = false;

export function connectElm(baudRate: string | number, serialPort: string, protocol: number) {
  if (isConnected()) return;
  leaving = false;
  endNotice("connection");
  connection.set({ connectDisabled: true, failed: false, details: `Connecting to ${portLabel(serialPort)}` });
  emit("connect-elm", {
    serialPort,
    baudRate: parseInt(String(baudRate)),
    protocol: parseInt(String(protocol)),
  });
}

export function connectWithChoices() {
  const { baudRate, serialPort, protocol } = connection.get();
  if (serialPort.trim() === "") return;
  connectElm(baudRate.trim(), serialPort.trim(), parseInt(protocol));
}

export function disconnectElm() {
  leaving = true;
  connection.set({ connectDisabled: true });
  emit("disconnect-elm");
}

export function refreshSerialPorts() {
  connection.set({ refreshingPorts: true });
  emit("get-serial-ports");
}

// Demo mode shows a baud rate of 0. When moving to a real port whose speed
// is not known, start from the most common ELM327 speed.
function useDefaultBaudRateIfUnset() {
  if (connection.get().baudRate.trim() === "0") connection.set({ baudRate: "38400" });
}

/** Demo mode in one step, for someone with no adapter. */
export function startDemo() {
  chooseSerialPort(DEMO_PORT);
  connectWithChoices();
}

export function chooseSerialPort(name: string) {
  connection.set({ serialPort: name });
  if (name === DEMO_PORT || adapterKind(name) !== "serial") {
    connection.set({ baudRate: "0" });
    return;
  }
  const port = connection.get().ports?.ports.find((p) => p.name === name);
  if (port?.isElm && port.baudRate) connection.set({ baudRate: String(port.baudRate) });
  else useDefaultBaudRateIfUnset();
}

// The USB adapter can stay connected while the car stops answering
// (ignition off). Show that instead of claiming a working connection.
function showVehicleState(payload: ConnectionStatus) {
  const port = payload.serialPort || "";
  const label = portLabel(port);

  if (payload.vehicleResponding === false) {
    // Once per silence: closing the notice doesn't bring it back. A new
    // reason from the adapter updates it while it's showing.
    const showing = notifications.get().items.some((n) => n.key === "car" && !n.removing);
    if (!connection.get().vehicleQuiet || showing) {
      const why = ["Check that the ignition is on.", payload.reason, "Still trying."].filter(Boolean).join(" ");
      notify({ key: "car", kind: "ongoing", text: "Your car isn't responding.", why });
    }
    connection.set({
      headerLabel: "ELM327 CONNECTED · VEHICLE NOT RESPONDING",
      details: `Adapter connected on ${label} · Waiting for the vehicle`,
      headerIcon: "/assets/icons/connected.png",
      vehicleQuiet: true,
    });
  } else {
    connection.set({
      headerLabel: `ELM327 CONNECTED VIA ${port === DEMO_PORT ? port : label.toUpperCase()}`,
      details: port === DEMO_PORT ? "Demo mode · Recorded readings" : `Connected on ${label}`,
      headerIcon: "/assets/icons/connected.png",
      vehicleQuiet: false,
    });
    endNotice("car");
  }
}

/** Counts connections, so delayed requests can tell theirs has ended. */
let connectionCount = 0;

listen<ConnectionStatus>("connection-status", async (payload) => {
  if (payload.connected) {
    if (isConnected()) {
      // Already connected: this is the vehicle starting or stopping to answer.
      const resumed = connection.get().vehicleQuiet && payload.vehicleResponding === true;
      showVehicleState(payload);
      if (resumed) {
        emit("get-pids");
        emit("get-readiness-tests");
        if (settings.get().values.autoCheckCodes) emit("get-dtcs");
      }
      return;
    }

    const serialPort = payload.serialPort ?? "";
    const baudRate = payload.baudRate ?? "";
    const protocol = String(payload.protocol ?? "0");
    const demo = serialPort === "DEMO MODE";

    showVehicleState(payload);
    connection.set({
      connected: true,
      failed: false,
      connectDisabled: true,
      recordReplayEnabled: !demo,
      demo,
      baudRate: String(baudRate),
      serialPort,
      protocol,
    });

    endNotice("connection");
    updateSettings({
      connectionConfig: { serialPort, baudRate, protocol: parseInt(protocol) },
    });

    const values = settings.get().values;
    if (!connection.get().vehicleQuiet && values.autoCheckCodes) emit("get-dtcs");
    emit("set-unit-preferences", values.unitPreferences);

    // Let the first readings arrive before asking for the slower lists,
    // unless this connection has ended (or been replaced) by then.
    const thisConnection = ++connectionCount;
    if (connection.get().vehicleQuiet) return;
    const stillConnected = () => isConnected() && !connection.get().vehicleQuiet && connectionCount === thisConnection;
    await sleep(demo ? 15000 : 7000);
    if (!stillConnected()) return;
    emit("get-pids");
    await sleep(2000);
    if (!stillConnected()) return;
    emit("get-readiness-tests");
    return;
  }

  if (!isConnected()) {
    // A connect attempt failed. Say why, and let the user try again.
    connection.set({ connectDisabled: false });
    if (payload.message) {
      connection.set({ details: payload.message, failed: true });
      // The Connection page says it already.
      if (ui.get().screen !== "connect-settings") {
        notify({ key: "connection", kind: "problem", text: "Couldn't connect.", why: payload.message, action: { label: "Try again", run: connectWithChoices } });
      }
    }
    return;
  }

  connection.set({
    connected: false,
    connectDisabled: false,
    headerLabel: "ELM327 NOT CONNECTED",
    details: "Not connected",
    headerIcon: "/assets/icons/not-connected.png",
    vehicleQuiet: false,
    recordReplayEnabled: false,
    demo: false,
  });
  vehicle.set({ details: null });
  endNotice("car");
  if (!leaving) {
    notify({
      key: "connection",
      kind: "problem",
      text: "The adapter disconnected.",
      why: "Check that it's plugged in and has power.",
      action: { label: "Connect again", run: connectWithChoices },
    });
  }
  leaving = false;
});

listen<SerialPortList | null>("update-serial-ports", (payload) => {
  console.log("received serial ports:", payload);
  connection.set({ ports: payload ?? null });
  // The first list arrives straight away and a second one follows once
  // every port has been checked, so keep spinning until then.
  if (payload && !payload.scanning) connection.set({ refreshingPorts: false });

  // An adapter that answered is selected, unless something already is.
  const { connected, connectDisabled, serialPort } = connection.get();
  // Bluetooth LE adapters can't be asked before connecting, so one is only
  // picked when it is the single candidate.
  const nearby = payload?.ports.filter((port) => port.kind === "bluetooth") ?? [];
  const found = payload?.ports.find((port) => port.isElm) ?? (nearby.length === 1 ? nearby[0] : undefined);
  if (found && !connected && !connectDisabled && serialPort === "") chooseSerialPort(found.name);
});

// ------------------------------------------------------------- vehicle

export interface VehicleDetails {
  vin: string;
  make: string;
  model: string;
  year: number | null;
}

export const vehicle = createStore({ details: null as VehicleDetails | null });

listen<VehicleDetails>("vehicle-details", (details) => vehicle.set({ details }));

/** Connects at startup when Preferences says so. */
export async function autoConnect() {
  // Give the backend a moment to start listening.
  await sleep(500);
  const values = settings.get().values;
  if (values.autoConnect && !isConnected() && values.connectionConfig) {
    showScreen("dashboard");
    connectElm(values.connectionConfig.baudRate, values.connectionConfig.serialPort, 0);
  }
}
