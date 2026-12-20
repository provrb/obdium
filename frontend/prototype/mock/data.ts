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
  r("Engine Oil Temp. (Mode 01)", "°C", 92, 0.3, 85, 100),
  r("Commanded EGR", "%", 0, 0, 0, 0),
  r("Fuel Rail Pressure", "no data", 0, 0, 0, 0),
];

export const SERIAL_PORTS = {
  ports: [
    { name: "COM3", kind: "serial", label: null, baudRate: 38400, isElm: true },
    { name: "wifi:192.168.0.10:35000", kind: "wifi", label: null, baudRate: null, isElm: true },
    { name: "ble:AA:BB:CC:DD:EE:FF", kind: "bluetooth", label: "VEEPEAK", baudRate: null, isElm: false },
    { name: "COM1", kind: "serial", label: null, baudRate: null, isElm: false },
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
  // Fuel pressure and boost aren't on this car: shows how that looks.
  ["01", "70", "Boost pressure control", "kPa", "(256*B+C)/32", false],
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
  { name: "Misfire", available: true, complete: true, thisDrive: true },
  { name: "Fuel System", available: true, complete: true, thisDrive: true },
  { name: "Components", available: true, complete: true, thisDrive: true },
  { name: "Catalyst", available: true, complete: false, thisDrive: false },
  { name: "Evaporative System", available: true, complete: false, thisDrive: false },
  { name: "Oxygen Sensor", available: true, complete: true, thisDrive: true },
  { name: "Oxygen Sensor Heater", available: true, complete: true, thisDrive: true },
  { name: "EGR and/or VVT System", available: true, complete: true, thisDrive: true },
  { name: "Heated Catalyst", available: false, complete: false },
  { name: "Secondary Air System", available: false, complete: false },
];

const result = (monitorId: number, testId: number, monitor: string, test: string, value: number, min: number | null, max: number | null, unit: string, decimals: number, outcome = "passed") => ({
  ecu: "7E8", monitorId, testId, monitor, test, value, min, max, unit, decimals, outcome,
  cylinder: monitorId >= 0xa1 && monitorId <= 0xad ? monitorId - 0xa1 : null,
});
export const MONITOR_TESTS = [
  result(0x01, 0x05, "Oxygen sensor, bank 1 sensor 1", "Rich to lean switch time", 42, null, 100, "ms", 0),
  result(0x21, 0x80, "Catalyst, bank 1", "", 0.48, null, 0.7, "", 3),
  result(0x31, 0x80, "Exhaust gas recirculation, bank 1", "", 0, null, null, "", 0, "not-run"),
  result(0x3c, 0x81, "Fuel vapour leak, 0.020 in", "", -1.2, -0.75, null, "kPa", 2, "failed"),
  result(0x41, 0x80, "Oxygen sensor heater, bank 1 sensor 1", "", 0.61, 0.3, 1.2, "A", 3),
  ...[0, 0, 37, 1].flatMap((count, i) => [
    result(0xa2 + i, 0x0b, `Misfire, cylinder ${i + 1}`, "Average over the last 10 drives", i === 2 ? 2 : 0, null, null, "", 0),
    result(0xa2 + i, 0x0c, `Misfire, cylinder ${i + 1}`, "This drive, or the last one", count, null, null, "", 0),
  ]),
];

/** The backend adds the request to names that a plain reading also has. */
const SHARED = /^(Engine oil temperature|Oil pressure|.* tire pressure)$/;
const makerReading = (code: string, to: string, name: string, system: string, unit: string, value: number | null, confidence = "confirmed", states: Record<string, string> | null = null, high = 200) => ({
  reading: {
    id: `mfr.${to}-${(parseInt(to, 16) + (to.startsWith("7E") ? 8 : 0x6a)).toString(16).toUpperCase()}.${code}.0-16`,
    name: SHARED.test(name) ? `${name} (${to} ${code.slice(0, 2)} ${code.slice(2)})` : name,
    system, unit, decimals: unit === "V" || unit === "bar" ? 2 : 0, low: 0, high, states, confidence,
    technical: `${to} ${code.slice(0, 2)} ${code.slice(2)}`, request: 0,
  },
  value,
});
/** A few of the Golf's, with what a check would find. Null: not answered. */
export const MAKER_READINGS = [
  makerReading("22F40C", "7E0", "Engine oil temperature", "Engine", "°C", 94),
  makerReading("221040", "7E0", "Oil pressure", "Engine", "bar", 2.35, "other-years", null, 8),
  makerReading("22116F", "7E0", "Knock sum, cylinder 1", "Engine", "", 0, "other-model"),
  makerReading("2211F0", "7E0", "Boost target", "Engine", "bar", null, "unconfirmed"),
  makerReading("22210B", "7E1", "Gearbox oil temperature", "Transmission", "°C", 81),
  makerReading("223808", "7E1", "Selected gear", "Transmission", "", 4, "confirmed", { 0: "Park", 1: "Reverse", 2: "Neutral", 3: "Drive 1", 4: "Drive 2" }),
  makerReading("222203", "714", "Distance to oil change", "Trips", "km", 8400, "confirmed", null, 30000),
  makerReading("222A01", "750", "Front left tire pressure", "Tires", "bar", 2.35, "confirmed", null, 5),
  makerReading("222A02", "750", "Front right tire pressure", "Tires", "bar", 2.32, "confirmed", null, 5),
  makerReading("222A03", "750", "Rear left tire pressure", "Tires", "bar", 1.71, "confirmed", null, 5),
  makerReading("222A04", "750", "Rear right tire pressure", "Tires", "bar", 2.28, "confirmed", null, 5),
  makerReading("222294", "714", "Battery voltage at the dash", "Electrical", "V", 14.1, "related-make", null, 16),
];

/** What a check hears from the Golf's older computers over VW TP 2.0: who
 *  they are, their faults, and some of their blocks. The window isn't told of
 *  these until they answer, and makes their names from their ids. */
const text = (id: string, text: string) => ({ id, value: { value: 0, unit: "", text } });
const number = (id: string, value: number, unit: string) => ({ id, value: { value, unit, text: null } });
export const MAKER_HIDDEN = [
  text("mfr.200-201.1A9B.0-0", "07K 906 055 CL"),
  text("mfr.200-201.1A9B.96-0", "0010"),
  text("mfr.200-201.1A9B.208-0", "2.5l R5/4V"),
  text("mfr.200-201.1802FF00.0-0", "16684 · P0300 Random/Multiple Cylinder Misfire Detected · Implausible signal · intermittent\n00285 · VW's own code · Open or short to ground · present · warning light on"),
  number("mfr.200-201.2101.0-24", 680, "RPM"),
  number("mfr.200-201.2101.24-24", 60, "°C"),
  number("mfr.200-201.2101.48-24", 3.5, "%"),
  number("mfr.200-201.2102.0-24", 680, "RPM"),
  number("mfr.200-201.2102.24-24", 18.4, "%"),
  number("mfr.200-201.2102.48-24", 2.55, "ms"),
  number("mfr.200-201.2102.72-24", 3.1, "g/s"),
  number("mfr.200-201.210F.0-24", 0, ""),
  number("mfr.200-201.210F.24-24", 0, ""),
  number("mfr.200-201.210F.48-24", 2, ""),
  number("mfr.200-201.2114.0-24", 0, "°"),
  number("mfr.200-201.2114.24-24", 1.5, "°"),
  text("mfr.200-201.2151.0-24", "WVWZZZ1KZDW000000 SAMPLE"),
  number("mfr.200-201.215D.0-24", 680, "RPM"),
  number("mfr.200-201.215D.48-24", -1.5, "°"),
  number("mfr.200-201.21FA.0-24", 12.7, "V"),
  text("mfr.200-202.1A9B.0-0", "09G 927 750 KT"),
  text("mfr.200-202.1A9B.208-0", "AQ 250-6F"),
  text("mfr.200-202.1802FF00.0-0", "None stored"),
  number("mfr.200-202.2101.0-24", 690, "RPM"),
  number("mfr.200-202.2101.24-24", 630, "RPM"),
  number("mfr.200-202.2101.48-24", 0, "RPM"),
  number("mfr.200-202.2106.0-24", 62, "°C"),
  text("mfr.200-203.1A9B.0-0", "1K0 907 379 BC"),
  text("mfr.200-203.1802FF00.0-0", "None stored"),
  number("mfr.200-203.2101.0-24", 0, "km/h"),
  number("mfr.200-203.2101.24-24", 0, "km/h"),
  number("mfr.200-203.2101.48-24", 0, "km/h"),
  number("mfr.200-203.2101.72-24", 0, "km/h"),
  number("mfr.200-203.2104.0-24", -1.2, "°"),
];

/** The plain readings those fill, and what the backend makes of them. */
export const MAKER_COMMON: { id: string; name: string; from: number; unit: string; value: number; text?: string }[] = [
  { id: "car.oil_pressure", name: "Oil pressure", from: 1, unit: "kPa", value: 235 },
  { id: "car.transmission_temperature", name: "Transmission temperature", from: 4, unit: "°C", value: 81 },
  { id: "car.gear_lever", name: "Gear lever", from: 5, unit: "", value: 23, text: "Drive" },
  { id: "car.gear", name: "Gear", from: 5, unit: "", value: 2, text: "2nd" },
  { id: "car.tire_pressure_fl", name: "Front left tire pressure", from: 7, unit: "kPa", value: 235 },
  { id: "car.tire_pressure_fr", name: "Front right tire pressure", from: 8, unit: "kPa", value: 232 },
  { id: "car.tire_pressure_rl", name: "Rear left tire pressure", from: 9, unit: "kPa", value: 171 },
  { id: "car.tire_pressure_rr", name: "Rear right tire pressure", from: 10, unit: "kPa", value: 228 },
];

export const DTCS = [
  {
    name: "P0171",
    status: "STORED",
    description: "System Too Lean (Bank 1)",
    location: "Powertrain",
    statusMeaning:
      "Confirmed fault. Emissions faults turn on the check engine light. The code stays until the fault is fixed and the code is cleared.",
    offline: { system: "Powertrain", area: "fuel and air metering", generic: true },
    guide: {"summary": "With closed-loop control the engine module corrects the injected fuel using the oxygen sensor: short-term fuel trim reacts within fractions of a second, long-term trim stores a learned base correction per load and speed range. Positive values mean fuel is being added because the mixture was lean, negative values mean fuel is being removed; around ±10 % is normal. P0171 means long-term trim on bank 1 is at its upper limit: the module already adds the maximum fuel and the mixture still stays lean. GM sets it at a long-term factor of about 1.30–1.36 (+30–36 %, engine-specific), Ford above +25 % with short-term trim above +1 %; it needs two trips and is suspended during heavy purge flow or intrusive tests. GM bulletins repeatedly trace it to leaking crankcase ventilation hoses or pipes on V6 and V8 engines; Ford found leaking direct injectors. P0171 together with P0174 points to a shared cause. Diagnosis hint: trims very high only at idle and normal under load point to an air leak; trims rising with load point to fuel shortage or an air flow sensor reading low. The oxygen sensor only reports what is in the exhaust and is rarely the cause.", "causes": [{"likelihood": "high", "cause": "Air leak after the air flow sensor (intake manifold gasket, vacuum hoses, throttle body gasket, brake booster line)"}, {"likelihood": "high", "cause": "Crankcase ventilation leaking or faulty (PCV hose, diaphragm in valve cover, oil cap, dipstick)"}, {"likelihood": "medium", "cause": "Air flow sensor dirty or drifting (measures too little air)"}, {"likelihood": "medium", "cause": "Fuel pressure or delivery too low (weak pump, clogged filter, regulator, tank nearly empty)"}, {"likelihood": "low", "cause": "Injectors clogged, or exhaust leak ahead of the oxygen sensor"}], "symptoms": ["Check engine light on (after two drive cycles)", "Rough or unsteady idle, possibly stalling", "Hesitation or lack of power when accelerating", "Hissing or whistling from the engine bay (air leak, PCV)"]},
  },
  {
    name: "P0301",
    status: "PENDING",
    description: "Cylinder 1 Misfire Detected",
    location: "Powertrain",
    statusMeaning: "Seen once, not yet confirmed. It becomes stored if it happens again on the next drive.",
    offline: { system: "Powertrain", area: "ignition system or misfire", generic: true },
    guide: {"summary": "The engine module detects misfire from crankshaft speed: a cylinder that does not fire gives no acceleration impulse. At a catalyst-damaging rate (CARB: at least 5 % per 200 revolutions) the warning light flashes; at an emissions-relevant rate (at least 1 % per 1,000 revolutions – GM about 2–5 %, Ford 0.9–1.5 %) it comes on after two trips. Ford and GM may shut off a misfiring cylinder's injector to protect the catalyst. P0301 means more than 90 % of the detected misfires fall on cylinder 1. Usual causes are the ignition coil or spark plug of that cylinder, its injector, or low compression; a quick test is to swap coil or plug with a neighbouring cylinder and see whether the misfire moves. Bulletins for four-cylinder engines name internal coil faults (Mazda) and plugs cracked during installation (FCA).", "causes": [{"likelihood": "high", "cause": "Ignition coil of cylinder 1 faulty (coil, connector, ground)"}, {"likelihood": "high", "cause": "Spark plug of cylinder 1 worn, sooted, cracked or wrongly gapped"}, {"likelihood": "medium", "cause": "Injector of cylinder 1 clogged or leaking, or its control"}, {"likelihood": "low", "cause": "Low compression on cylinder 1 (valve, rings, head gasket) or local false air"}, {"likelihood": "low", "cause": "Water or oil in the plug well"}], "symptoms": ["Check engine light on, flashing at a catalyst-damaging rate", "Rough idle, jerking, vibration", "Loss of power, hesitation", "Smell of unburnt fuel, higher consumption"]},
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
  allowSpaces: false,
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

/** Every field the backend's VehicleInfoExtended sends, with its "N/A" and
 *  "-1" for the ones it has no value for. Example values, not a real lookup. */
export const VIN_DECODED = {
  error_msg: "Decoded example VIN (prototype data).",
  vin: VEHICLE.vin,
  make: "VOLKSWAGEN",
  model: "Golf",
  model_year: "2015",
  engine_model: "N/A",
  cylinder_count: "4",
  axel_count: "2",
  traction_control: "Standard",
  plant_country: "MEXICO",
  plant_city: "PUEBLA",
  plant_state: "Not Applicable",
  semi_auto_headlamp_beam_switching: "N/A",
  dynamic_brake_support: "Standard",
  airbag_locations_knee: "N/A",
  airbag_locations_side: "1st Row (Driver and Passenger)",
  drive_type: "FWD/Front-Wheel Drive",
  fuel_type: "Gasoline",
  fuel_delivery_type: "Stoichiometric Gasoline Direct Injection (SGDI)",
  engine_manufacturer: "Volkswagen",
  anti_lock_braking_system: "Standard",
  transmission_style: "Automatic",
  steering_location: "Left-Hand Drive (LHD)",
  keyless_ignition: "Optional",
  top_speed: "-1",
  daytime_running_light: "Standard",
  window_auto_reverse: "N/A",
  airbag_locations_front: "1st Row (Driver and Passenger)",
  front_wheel_size: "16",
  rear_wheel_size: "16",
  automatic_crash_notification: "N/A",
  trim: "TSI S",
  transmission_speeds: "6",
  vehicle_base_price: "-1",
  number_of_rows: "2",
  number_of_seats: "5",
  brake_system: "Hydraulic",
  engine_displacement: "1.8",
  gross_vehicle_weight_rating: "Class 1C: 4,001 - 5,000 lb (1,814 - 2,268 kg)",
  airbag_locations_curtain: "1st and 2nd Rows",
  backup_camera: "Optional",
  body_style: "Hatchback/Liftback/Notchback",
  vehicle_manufacturer: "VOLKSWAGEN DE MEXICO SA DE CV",
};
