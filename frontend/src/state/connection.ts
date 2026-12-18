// The ELM327 connection: what the header and Connect screen show, the
// choices on the Connect screen, and what happens when the backend reports a
// connection or disconnection (connection-status).

import { createStore } from "../lib/store";
import { emit, listen, sleep } from "../tauri";
import { addNotification } from "./notifications";
import { settings, updateSettings } from "./settings";

export const PROTOCOLS: { value: string; label: string }[] = [
  { value: "0", label: "AUTOMATIC" },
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

export const BAUD_RATES = ["38400", "115200", "9600", "57600", "230400", "4800"];

export interface SerialPortCandidate {
  name: string;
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
}

export const connection = createStore({
  connected: false,
  /** CONNECT is disabled while an attempt is in progress or connected. */
  connectDisabled: false,
  headerLabel: "ELM327 NOT CONNECTED",
  headerIcon: "/assets/icons/not-connected.png",
  vehicleQuiet: false,
  details: "Not connected yet",
  demo: false,
  /** Recording and replaying responses only works with a real adapter. */
  recordReplayEnabled: false,

  protocol: "0",
  serialPort: "DEMO MODE",
  baudRate: "38400",
  ports: null as SerialPortList | null,
  refreshingPorts: false,
});

export const isConnected = () => connection.get().connected;

export function connectElm(baudRate: string | number, serialPort: string, protocol: number) {
  if (isConnected()) return;
  connection.set({ connectDisabled: true });
  emit("connect-elm", {
    serialPort,
    baudRate: parseInt(String(baudRate)),
    protocol: parseInt(String(protocol)),
  });
}

export function connectWithChoices() {
  const { baudRate, serialPort, protocol } = connection.get();
  connectElm(baudRate.trim(), serialPort.trim(), parseInt(protocol));
}

export function disconnectElm() {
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

export function chooseSerialPort(name: string) {
  connection.set({ serialPort: name });
  if (name === "DEMO MODE") {
    connection.set({ baudRate: "0" });
    return;
  }
  const port = connection.get().ports?.ports.find((p) => p.name === name);
  if (port?.isElm && port.baudRate) connection.set({ baudRate: String(port.baudRate) });
  else useDefaultBaudRateIfUnset();
}

// The USB adapter can stay connected while the car stops answering
// (ignition off). Show that instead of claiming a working connection.
function showVehicleState(payload: ConnectionStatus, notify: boolean) {
  const port = (payload.serialPort || "").toUpperCase();

  if (payload.vehicleResponding === false) {
    connection.set({
      headerLabel: "ELM327 CONNECTED · VEHICLE NOT RESPONDING",
      details: `Adapter connected on ${port} · Waiting for the vehicle`,
      headerIcon: "/assets/icons/connected.png",
      vehicleQuiet: true,
    });
    if (notify) addNotification("VEHICLE NOT RESPONDING", payload.message);
  } else {
    connection.set({
      headerLabel: `ELM327 CONNECTED VIA ${port}`,
      details: port === "DEMO MODE" ? "Demo mode · Recorded readings" : `Connected on ${port}`,
      headerIcon: "/assets/icons/connected.png",
      vehicleQuiet: false,
    });
    if (notify) addNotification("VEHICLE RESPONDING", payload.message);
  }
}

/** Counts connections, so delayed requests can tell theirs has ended. */
let connectionCount = 0;

listen<ConnectionStatus>("connection-status", async (payload) => {
  if (payload.connected) {
    if (isConnected()) {
      // Already connected: this is the vehicle starting or stopping to answer.
      const resumed = connection.get().vehicleQuiet && payload.vehicleResponding === true;
      showVehicleState(payload, true);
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

    showVehicleState(payload, false);
    connection.set({
      connected: true,
      connectDisabled: true,
      recordReplayEnabled: !demo,
      demo,
      baudRate: String(baudRate),
      serialPort,
      protocol,
    });

    addNotification("CONNECTED VIA ELM", payload.message);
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
      connection.set({ details: payload.message.toUpperCase() });
      addNotification("COULD NOT CONNECT", payload.message);
    }
    return;
  }

  connection.set({
    connected: false,
    connectDisabled: false,
    headerLabel: "ELM327 NOT CONNECTED",
    details: "Not connected yet",
    headerIcon: "/assets/icons/not-connected.png",
    vehicleQuiet: false,
    recordReplayEnabled: false,
    demo: false,
  });
  vehicle.set({ details: null });
  addNotification("DISCONNECTED FROM ELM", payload.message);
});

listen<SerialPortList | null>("update-serial-ports", (payload) => {
  console.log("received serial ports:", payload);
  connection.set({ ports: payload ?? null });
  // The first list arrives straight away and a second one follows once
  // every port has been checked, so keep spinning until then.
  if (payload && !payload.scanning) connection.set({ refreshingPorts: false });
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
    connectElm(values.connectionConfig.baudRate, values.connectionConfig.serialPort, 0);
  }
}
