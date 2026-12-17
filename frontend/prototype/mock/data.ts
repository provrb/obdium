// Example data for the design prototype only. None of it was read from a
// vehicle: the car, the VIN and every value are made up.

export const VEHICLE = { vin: "3VW2K7AJ5FM230423", make: "VOLKSWAGEN", model: "Golf", year: 2015 };

export interface MockReading {
  name: string;
  unit: string;
  value: number;
  spread: number;
  min: number;
  max: number;
  decimals: number;
}

const r = (name: string, unit: string, value: number, spread: number, min: number, max: number, decimals = 0): MockReading => ({
  name,
  unit,
  value,
  spread,
  min,
  max,
  decimals,
});

export const READINGS: MockReading[] = [
  r("Engine Speed", "RPM", 790, 45, 680, 3100),
  r("Vehicle Speed", "km/h", 0, 0, 0, 0),
  r("Engine Load", "%", 23.6, 1.4, 15, 45, 1),
  r("Coolant Temp.", "°C", 89, 0.4, 84, 95),
  r("Intake Air Temp.", "°C", 29, 0.3, 25, 36),
  r("Throttle Pos.", "%", 14.5, 0.5, 12, 22, 1),
  r("MAF Airflow Rate", "g/s", 3.41, 0.16, 2.5, 7, 2),
  r("Intake Manifold Abs. Pressure", "kPa", 34, 1.2, 28, 48),
  r("Timing Advance", "°", 9.5, 0.8, 4, 16, 1),
  r("Short Term Fuel Trim (Bank 1)", "%", 1.6, 0.8, -6, 6, 1),
  r("Long Term Fuel Trim (Bank 1)", "%", 3.9, 0.05, 3, 5, 1),
  r("Control Module Voltage", "V", 14.21, 0.04, 13.8, 14.5, 2),
  r("O2 Sensor (1) Voltage (1)", "V", 0.45, 0.3, 0.05, 0.9, 2),
  r("Fuel Tank Level", "%", 61.2, 0, 61, 62, 1),
  r("Absolute Barometric Pressure", "kPa", 101, 0, 101, 101),
  r("Engine Oil Temp.", "°C", 92, 0.3, 85, 100),
  r("Commanded EGR", "%", 0, 0, 0, 0),
  r("Fuel Rail Pressure", "no data", 0, 0, 0, 0),
];

export const SERIAL_PORTS = {
  ports: [
    { name: "COM3", baudRate: 38400, isElm: true },
    { name: "COM1", baudRate: null, isElm: false },
  ],
  scanning: false,
  checked: true,
};

// [mode, pid, name, unit, formula, supported]
const PIDS: [string, string, string, string, string, boolean][] = [
  ["01", "04", "Calculated engine load", "%", "100/255*A", true],
  ["01", "05", "Engine coolant temperature", "°C", "A-40", true],
  ["01", "06", "Short term fuel trim (bank 1)", "%", "100/128*A-100", true],
  ["01", "07", "Long term fuel trim (bank 1)", "%", "100/128*A-100", true],
  ["01", "0A", "Fuel pressure", "kPa", "3*A", false],
  ["01", "0B", "Intake manifold absolute pressure", "kPa", "A", true],
  ["01", "0C", "Engine speed", "RPM", "(256*A+B)/4", true],
  ["01", "0D", "Vehicle speed", "km/h", "A", true],
  ["01", "0E", "Timing advance", "°", "A/2-64", true],
  ["01", "0F", "Intake air temperature", "°C", "A-40", true],
  ["01", "10", "MAF air flow rate", "g/s", "(256*A+B)/100", true],
  ["01", "11", "Throttle position", "%", "100/255*A", true],
  ["01", "14", "Oxygen sensor 1 voltage", "V", "A/200", true],
  ["01", "1F", "Run time since engine start", "s", "256*A+B", true],
  ["01", "21", "Distance traveled with MIL on", "km", "256*A+B", true],
  ["01", "23", "Fuel rail gauge pressure", "kPa", "10*(256*A+B)", false],
  ["01", "2C", "Commanded EGR", "%", "100/255*A", true],
  ["01", "2F", "Fuel tank level input", "%", "100/255*A", true],
  ["01", "33", "Absolute barometric pressure", "kPa", "A", true],
  ["01", "42", "Control module voltage", "V", "(256*A+B)/1000", true],
  ["01", "46", "Ambient air temperature", "°C", "A-40", false],
  ["01", "5C", "Engine oil temperature", "°C", "A-40", true],
  ["01", "5E", "Engine fuel rate", "L/h", "(256*A+B)/20", false],
];

export const PID_INDEX = PIDS.map(([mode, pid, pidName, unit, formula, supported]) => ({
  mode,
  pid,
  pidName,
  unit,
  formula,
  supported,
}));

export const READINESS = [
  { name: "Misfire", available: true, complete: true },
  { name: "Fuel System", available: true, complete: true },
  { name: "Components", available: true, complete: true },
  { name: "Catalyst", available: true, complete: false },
  { name: "Evaporative System", available: true, complete: false },
  { name: "Oxygen Sensor", available: true, complete: true },
  { name: "Oxygen Sensor Heater", available: true, complete: true },
  { name: "EGR and/or VVT System", available: true, complete: true },
  { name: "Heated Catalyst", available: false, complete: false },
  { name: "Secondary Air System", available: false, complete: false },
];

export const DTCS = [
  {
    name: "P0171",
    status: "STORED",
    description: "System Too Lean (Bank 1)",
    location: "Powertrain",
    statusMeaning:
      "Confirmed fault. For emissions faults it turns on the check engine light, and it stays stored until it is fixed and cleared.",
    offline: { system: "Powertrain", area: "fuel and air metering", generic: true },
  },
  {
    name: "P0301",
    status: "PENDING",
    description: "Cylinder 1 Misfire Detected",
    location: "Powertrain",
    statusMeaning: "Seen once, not yet confirmed. It becomes stored if it happens again on the next drive.",
    offline: { system: "Powertrain", area: "ignition system or misfire", generic: true },
  },
];

export const FREEZE_FRAME = {
  code: "P0171",
  readings: [
    { name: "Engine speed", value: "2,240 RPM" },
    { name: "Vehicle speed", value: "86 km/h" },
    { name: "Coolant temperature", value: "90 °C" },
    { name: "Short term fuel trim", value: "+12.5 %" },
    { name: "Long term fuel trim", value: "+18.0 %" },
  ],
};

export const MCP_STATUS = {
  running: false,
  allowWrites: false,
  clients: [
    { id: "claude-code", name: "Claude Code", enabled: false, detected: true },
    { id: "claude-desktop", name: "Claude Desktop", enabled: false, detected: true },
    { id: "cursor", name: "Cursor", enabled: false, detected: false },
  ],
  error: null,
};

export const AI_STATUS = {
  providers: [{ id: "claude", name: "Claude", kind: "api", ready: false, keyUrl: "https://console.anthropic.com/" }],
};

export const VIN_DECODED = {
  make: "VOLKSWAGEN",
  model: "Golf",
  model_year: "2015",
  body_class: "Hatchback",
  engine: "1.8L I4 turbo",
  fuel_type: "Gasoline",
  plant_country: "Mexico",
  error_msg: "Decoded example VIN (prototype data).",
};
