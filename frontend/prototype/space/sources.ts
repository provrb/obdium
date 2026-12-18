// The data sources a Space can bind to, in the prototype. Ids follow the
// proposal's grammar (namespace.path): obd.01.0C is service 01 PID 0C,
// adapter.voltage is the adapter's ATRV reply. In the app this catalog
// comes from Rust (src/source/catalog.rs); here it is a hand-written subset
// matching the mock readings in prototype/mock/data.ts.

export type SourceKind = "number" | "status";

export interface SourceInfo {
  id: string;
  name: string;
  /** How a technician knows it: "010C", "ATRV". */
  technical: string;
  kind: SourceKind;
  unit: string;
  decimals: number;
  /** For gauges and bars: the reading's sensible range. */
  range: [number, number];
  /** What has to be answering before this can be read. */
  requires: "adapter" | "vehicle";
  /** Measured by the car or adapter, or worked out from other readings. */
  provenance: "measured" | "derived";
  /** How often it is normally read, in milliseconds. Older than about
   *  three times this and it shows as stale. */
  interval: number;
  /** The update-card name the legacy backend sends it as. */
  legacy?: string;
  /** False when the example car's support bitmap doesn't list it. */
  supported?: false;
  category: "Electrical" | "Engine" | "Fuel and air" | "Temperatures" | "Vehicle";
}

const obd = (
  pid: string,
  name: string,
  unit: string,
  decimals: number,
  range: [number, number],
  category: SourceInfo["category"],
  legacy: string,
  extra: Partial<SourceInfo> = {},
): SourceInfo => ({
  id: `obd.01.${pid}`,
  name,
  technical: `01${pid}`,
  kind: "number",
  unit,
  decimals,
  range,
  requires: "vehicle",
  provenance: "measured",
  interval: 1000,
  legacy,
  category,
  ...extra,
});

export const SOURCES: SourceInfo[] = [
  {
    id: "adapter.voltage",
    name: "Adapter supply voltage",
    technical: "ATRV",
    legacy: "Adapter supply voltage",
    kind: "number",
    unit: "V",
    decimals: 1,
    range: [10, 16],
    requires: "adapter",
    provenance: "measured",
    interval: 500,
    category: "Electrical",
  },
  obd("42", "Control module voltage", "V", 2, [10, 16], "Electrical", "Control Module Voltage"),
  obd("0C", "Engine speed", "rpm", 0, [0, 7000], "Engine", "Engine Speed"),
  obd("0D", "Vehicle speed", "km/h", 0, [0, 240], "Vehicle", "Vehicle Speed"),
  obd("04", "Engine load", "%", 1, [0, 100], "Engine", "Engine Load"),
  obd("11", "Throttle position", "%", 1, [0, 100], "Engine", "Throttle Pos."),
  obd("0E", "Timing advance", "°", 1, [-20, 40], "Engine", "Timing Advance"),
  obd("05", "Coolant temperature", "°C", 0, [-40, 130], "Temperatures", "Coolant Temp."),
  obd("0F", "Intake air temperature", "°C", 0, [-40, 80], "Temperatures", "Intake Air Temp."),
  obd("5C", "Engine oil temperature", "°C", 0, [-40, 150], "Temperatures", "Engine Oil Temp."),
  obd("10", "Mass airflow", "g/s", 2, [0, 50], "Fuel and air", "MAF Airflow Rate"),
  obd("0B", "Intake manifold pressure", "kPa", 0, [0, 255], "Fuel and air", "Intake Manifold Abs. Pressure"),
  obd("06", "Short term fuel trim, bank 1", "%", 1, [-25, 25], "Fuel and air", "Short Term Fuel Trim (Bank 1)"),
  obd("07", "Long term fuel trim, bank 1", "%", 1, [-25, 25], "Fuel and air", "Long Term Fuel Trim (Bank 1)"),
  obd("14", "Oxygen sensor 1 voltage", "V", 2, [0, 1.275], "Fuel and air", "O2 Sensor (1) Voltage (1)"),
  obd("22", "Fuel rail pressure", "kPa", 0, [0, 5200], "Fuel and air", "Fuel Rail Pressure"),
  obd("23", "Fuel rail gauge pressure", "kPa", 0, [0, 20000], "Fuel and air", "Fuel Rail Gauge Pressure"),
  // Read slowly: it barely changes, so it spends part of each cycle stale.
  obd("2F", "Fuel tank level", "%", 1, [0, 100], "Fuel and air", "Fuel Tank Level", { interval: 6000 }),
  obd("33", "Barometric pressure", "kPa", 0, [70, 110], "Fuel and air", "Absolute Barometric Pressure"),
  obd("2C", "Commanded EGR", "%", 0, [0, 100], "Engine", "Commanded EGR"),
  // Not in the example car's PID list: shows what an unsupported binding
  // looks like, and lets a fallback candidate take over.
  obd("70", "Boost pressure", "kPa", 0, [0, 300], "Fuel and air", "Boost Pressure", { supported: false }),
  {
    id: "adapter.connection",
    name: "Connection",
    technical: "Adapter and vehicle",
    kind: "status",
    unit: "",
    decimals: 0,
    range: [0, 0],
    requires: "adapter",
    provenance: "measured",
    interval: 1000,
    category: "Vehicle",
  },
  {
    id: "vehicle.engine_running",
    name: "Engine running",
    technical: "From engine speed",
    kind: "status",
    unit: "",
    decimals: 0,
    range: [0, 0],
    requires: "vehicle",
    provenance: "derived",
    interval: 1000,
    category: "Engine",
  },
];

const byId = new Map(SOURCES.map((source) => [source.id, source]));
const byLegacy = new Map(SOURCES.filter((s) => s.legacy).map((source) => [source.legacy!.toLowerCase(), source]));

byLegacy.set("engine oil temp. (mode 01)", byId.get("obd.01.5C")!);

export const sourceInfo = (id: string) => byId.get(id);
export const sourceForLegacy = (name: string) => byLegacy.get(name.trim().toLowerCase());

/** A value at the source's precision: 12.62 V, never 13. */
export function formatValue(source: SourceInfo, value: number) {
  return value.toLocaleString(undefined, {
    minimumFractionDigits: source.decimals,
    maximumFractionDigits: source.decimals,
  });
}
