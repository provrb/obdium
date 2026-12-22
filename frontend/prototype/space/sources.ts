// The data sources a Space can bind to, in the prototype. Ids follow the
// proposal's grammar (namespace.path): obd.01.0C is service 01 PID 0C,
// adapter.voltage is the adapter's ATRV reply. The other half of this list
// is backend/src/sources.rs, which also says what is sent to the car. This
// list adds plain names and ranges; a test there checks none is missing.

import { createStore } from "../../src/lib/store";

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
  /** One of the standard ones, or the system a maker reading belongs to. */
  category: "Electrical" | "Engine" | "Fuel and air" | "Temperatures" | "Vehicle" | (string & {});
  /** For readings that are words: what each value means. */
  states?: Record<string, string>;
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

// How often the backend asks for a reading that is on screen.
const FAST = { interval: 250 };
const SLOW = { interval: 2000 };
const RARE = { interval: 5000 };

// `fuel_system_status` in backend/src/pid/diagnostics.rs says the same.
const FUEL_SYSTEM = {
  1: "Open loop (engine still warming up)",
  2: "Closed loop (normal)",
  4: "Open loop (load or deceleration)",
  8: "Open loop (system fault)",
  16: "Closed loop (sensor fault)",
};

/** A reading many cars have and each maker sends its own way. The backend
 *  finds the maker's request for it, and turns every maker's units and words
 *  into these (backend/src/common.rs). */
const car = (
  id: string,
  name: string,
  unit: string,
  decimals: number,
  range: [number, number],
  category: SourceInfo["category"],
  extra: Partial<SourceInfo> = {},
): SourceInfo => ({
  id: `car.${id}`,
  name,
  technical: "Maker",
  kind: "number",
  unit,
  decimals,
  range,
  requires: "vehicle",
  provenance: "measured",
  interval: 1000,
  legacy: name,
  category,
  ...extra,
});

const LEVER = { 20: "Park", 21: "Reverse", 22: "Neutral", 23: "Drive", 24: "Low", 25: "Manual" };
const GEAR = {
  0: "No gear", 1: "1st", 2: "2nd", 3: "3rd", 4: "4th", 5: "5th", 6: "6th", 7: "7th", 8: "8th", 9: "9th", 10: "10th",
  // GM sends the same for both.
  11: "1st, or not driving",
  ...LEVER,
};

const AT_EACH_WHEEL = [["fl", "Front left"], ["fr", "Front right"], ["rl", "Rear left"], ["rr", "Rear right"]];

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
    ...FAST,
    category: "Electrical",
  },
  obd("42", "Control module voltage", "V", 2, [10, 16], "Electrical", "Control Module Voltage"),
  obd("0C", "Engine speed", "rpm", 0, [0, 7000], "Engine", "Engine Speed", FAST),
  obd("0D", "Vehicle speed", "km/h", 0, [0, 240], "Vehicle", "Vehicle Speed", FAST),
  obd("04", "Engine load", "%", 1, [0, 100], "Engine", "Engine Load"),
  obd("11", "Throttle position", "%", 1, [0, 100], "Engine", "Throttle Pos.", FAST),
  obd("0E", "Timing advance", "°", 1, [-20, 40], "Engine", "Timing Advance"),
  obd("05", "Coolant temperature", "°C", 0, [-40, 130], "Temperatures", "Coolant Temp.", SLOW),
  obd("0F", "Intake air temperature", "°C", 0, [-40, 80], "Temperatures", "Intake Air Temp.", SLOW),
  obd("5C", "Engine oil temperature", "°C", 0, [-40, 150], "Temperatures", "Engine Oil Temp. (Mode 01)", SLOW),
  obd("10", "Mass airflow", "g/s", 2, [0, 50], "Fuel and air", "MAF Airflow Rate"),
  obd("0B", "Intake manifold pressure", "kPa", 0, [0, 255], "Fuel and air", "Intake Manifold Abs. Pressure"),
  obd("06", "Short term fuel trim, bank 1", "%", 1, [-25, 25], "Fuel and air", "Short Term Fuel Trim (Bank 1)"),
  obd("07", "Long term fuel trim, bank 1", "%", 1, [-25, 25], "Fuel and air", "Long Term Fuel Trim (Bank 1)"),
  obd("14", "Oxygen sensor 1 voltage", "V", 2, [0, 1.275], "Fuel and air", "O2 Sensor (1) Voltage (1)"),
  obd("22", "Fuel rail pressure", "kPa", 0, [0, 5200], "Fuel and air", "Fuel Rail Pressure"),
  obd("23", "Fuel rail gauge pressure", "kPa", 0, [0, 250000], "Fuel and air", "Fuel Rail Gauge Pressure"),
  obd("2F", "Fuel tank level", "%", 1, [0, 100], "Fuel and air", "Fuel Tank Level", RARE),
  obd("33", "Barometric pressure", "kPa", 0, [70, 110], "Fuel and air", "Absolute Barometric Pressure", RARE),
  obd("2C", "Commanded EGR", "%", 0, [0, 100], "Engine", "Commanded EGR"),
  obd("08", "Short term fuel trim, bank 2", "%", 1, [-25, 25], "Fuel and air", "Short Term Fuel Trim (Bank 2)"),
  obd("09", "Long term fuel trim, bank 2", "%", 1, [-25, 25], "Fuel and air", "Long Term Fuel Trim (Bank 2)"),
  obd("0A", "Fuel pressure", "kPa", 0, [0, 765], "Fuel and air", "Fuel Pressure"),
  obd("32", "EVAP vapor pressure", "Pa", 0, [-8192, 8192], "Fuel and air", "EVAP System Vapor Pressure", SLOW),
  obd("9D", "Engine fuel rate", "g/s", 2, [0, 50], "Fuel and air", "Engine Fuel Rate"),
  obd("74", "Turbocharger speed", "rpm", 0, [0, 250000], "Engine", "Turbocharger RPM"),
  obd("2D", "EGR error", "%", 1, [-100, 100], "Engine", "EGR Error"),
  obd("2E", "Commanded EVAP purge", "%", 1, [0, 100], "Fuel and air", "Commanded EVAP Purge"),
  obd("45", "Relative throttle position", "%", 1, [0, 100], "Engine", "Relative Throttle Pos."),
  obd("47", "Throttle position B", "%", 1, [0, 100], "Engine", "Abs. Throttle Pos. (B)"),
  obd("48", "Throttle position C", "%", 1, [0, 100], "Engine", "Abs. Throttle Pos. (C)"),
  obd("49", "Accelerator pedal position D", "%", 1, [0, 100], "Engine", "Accelerator Pedal Pos. (D)"),
  obd("4A", "Accelerator pedal position E", "%", 1, [0, 100], "Engine", "Accelerator Pedal Pos. (E)"),
  obd("4B", "Accelerator pedal position F", "%", 1, [0, 100], "Engine", "Accelerator Pedal Pos. (F)"),
  obd("61", "Demanded engine torque", "%", 1, [-125, 130], "Engine", "Drivers Demand Engine Torque"),
  obd("62", "Actual engine torque", "%", 1, [-125, 130], "Engine", "Actual Engine Torque"),
  obd("63", "Reference engine torque", "Nm", 0, [0, 1000], "Engine", "Reference Engine Torque", RARE),
  obd("5D", "Fuel injection timing", "°", 1, [-30, 60], "Fuel and air", "Fuel Injection Timing"),
  obd("A2", "Cylinder fuel rate", "mg/stroke", 1, [0, 100], "Fuel and air", "Cylinder Fuel Rate"),
  obd("50", "Maximum mass airflow", "g/s", 2, [0, 500], "Fuel and air", "MAF Maximum Airflow Rate", RARE),
  obd("52", "Ethanol in fuel", "%", 1, [0, 100], "Fuel and air", "Ethanol Fuel Percentage", RARE),
  obd("46", "Outside air temperature", "°C", 0, [-40, 60], "Temperatures", "Ambient Air Temp.", SLOW),
  obd("67", "Coolant temperature, sensor A", "°C", 0, [-40, 130], "Temperatures", "Coolant Temp. (Sensors: A)", SLOW),
  obd("3C", "Catalyst temperature, bank 1 sensor 1", "°C", 0, [0, 1000], "Temperatures", "Catalyst Temp. (Bank 1: Sensor 1)", SLOW),
  obd("3E", "Catalyst temperature, bank 1 sensor 2", "°C", 0, [0, 1000], "Temperatures", "Catalyst Temp. (Bank 1: Sensor 2)", SLOW),
  obd("3D", "Catalyst temperature, bank 2 sensor 1", "°C", 0, [0, 1000], "Temperatures", "Catalyst Temp. (Bank 2: Sensor 1)", SLOW),
  obd("3F", "Catalyst temperature, bank 2 sensor 2", "°C", 0, [0, 1000], "Temperatures", "Catalyst Temp. (Bank 2: Sensor 2)", SLOW),
  obd("15", "Oxygen sensor 2 voltage", "V", 2, [0, 1.275], "Fuel and air", "O2 Sensor (2) Voltage (1)"),
  obd("16", "Oxygen sensor 3 voltage", "V", 2, [0, 1.275], "Fuel and air", "O2 Sensor (3) Voltage (1)"),
  obd("17", "Oxygen sensor 4 voltage", "V", 2, [0, 1.275], "Fuel and air", "O2 Sensor (4) Voltage (1)"),
  obd("18", "Oxygen sensor 5 voltage", "V", 2, [0, 1.275], "Fuel and air", "O2 Sensor (5) Voltage (1)"),
  obd("19", "Oxygen sensor 6 voltage", "V", 2, [0, 1.275], "Fuel and air", "O2 Sensor (6) Voltage (1)"),
  obd("1A", "Oxygen sensor 7 voltage", "V", 2, [0, 1.275], "Fuel and air", "O2 Sensor (7) Voltage (1)"),
  obd("1B", "Oxygen sensor 8 voltage", "V", 2, [0, 1.275], "Fuel and air", "O2 Sensor (8) Voltage (1)"),
  obd("24", "Oxygen sensor 1 lambda", "", 3, [0, 2], "Fuel and air", "O2 Sensor (1) Lambda"),
  obd("25", "Oxygen sensor 2 lambda", "", 3, [0, 2], "Fuel and air", "O2 Sensor (2) Lambda"),
  obd("26", "Oxygen sensor 3 lambda", "", 3, [0, 2], "Fuel and air", "O2 Sensor (3) Lambda"),
  obd("27", "Oxygen sensor 4 lambda", "", 3, [0, 2], "Fuel and air", "O2 Sensor (4) Lambda"),
  obd("28", "Oxygen sensor 5 lambda", "", 3, [0, 2], "Fuel and air", "O2 Sensor (5) Lambda"),
  obd("29", "Oxygen sensor 6 lambda", "", 3, [0, 2], "Fuel and air", "O2 Sensor (6) Lambda"),
  obd("2A", "Oxygen sensor 7 lambda", "", 3, [0, 2], "Fuel and air", "O2 Sensor (7) Lambda"),
  obd("2B", "Oxygen sensor 8 lambda", "", 3, [0, 2], "Fuel and air", "O2 Sensor (8) Lambda"),
  obd("1F", "Run time since start", "s", 0, [0, 7200], "Engine", "Engine Runtime (Session)", SLOW),
  obd("A6", "Odometer", "km", 0, [0, 500000], "Vehicle", "Odometer", RARE),
  obd("21", "Distance with the check engine light on", "km", 0, [0, 1000], "Vehicle", "Dist. With Check Engine Light", RARE),
  obd("4D", "Time with the check engine light on", "mins", 0, [0, 6000], "Vehicle", "Time With Check Engine Light", RARE),
  obd("31", "Distance since codes cleared", "km", 0, [0, 10000], "Vehicle", "Dist. Since Codes Cleared", RARE),
  obd("4E", "Time since codes cleared", "mins", 0, [0, 60000], "Vehicle", "Time Since Codes Cleared", RARE),
  obd("30", "Warm-ups since codes cleared", "", 0, [0, 255], "Vehicle", "Warm-Ups Since Codes Cleared", RARE),
  obd("34", "Wideband oxygen sensor 1 lambda", "", 3, [0, 2], "Fuel and air", "Wideband O2 Sensor (1) Lambda"),
  obd("35", "Wideband oxygen sensor 2 lambda", "", 3, [0, 2], "Fuel and air", "Wideband O2 Sensor (2) Lambda"),
  obd("36", "Wideband oxygen sensor 3 lambda", "", 3, [0, 2], "Fuel and air", "Wideband O2 Sensor (3) Lambda"),
  obd("37", "Wideband oxygen sensor 4 lambda", "", 3, [0, 2], "Fuel and air", "Wideband O2 Sensor (4) Lambda"),
  obd("38", "Wideband oxygen sensor 5 lambda", "", 3, [0, 2], "Fuel and air", "Wideband O2 Sensor (5) Lambda"),
  obd("39", "Wideband oxygen sensor 6 lambda", "", 3, [0, 2], "Fuel and air", "Wideband O2 Sensor (6) Lambda"),
  obd("3A", "Wideband oxygen sensor 7 lambda", "", 3, [0, 2], "Fuel and air", "Wideband O2 Sensor (7) Lambda"),
  obd("3B", "Wideband oxygen sensor 8 lambda", "", 3, [0, 2], "Fuel and air", "Wideband O2 Sensor (8) Lambda"),
  obd("03", "Fuel system status", "", 0, [0, 16], "Fuel and air", "Fuel System Status", { states: FUEL_SYSTEM }),
  obd("44", "Commanded lambda", "", 3, [0, 2], "Fuel and air", "Commanded Lambda"),
  obd("43", "Absolute load", "%", 1, [0, 200], "Engine", "Absolute Load"),
  obd("59", "Fuel rail pressure, absolute", "kPa", 0, [0, 200000], "Fuel and air", "Fuel Rail Abs. Pressure"),
  obd("5E", "Fuel use", "L/h", 1, [0, 40], "Fuel and air", "Fuel Use"),
  obd("78", "Exhaust gas temperature, bank 1", "°C", 0, [0, 900], "Temperatures", "Exhaust Gas Temp. (Bank 1: Sensor 1)", SLOW),
  obd("79", "Exhaust gas temperature, bank 2", "°C", 0, [0, 900], "Temperatures", "Exhaust Gas Temp. (Bank 2: Sensor 1)", SLOW),
  obd("7A", "Particulate filter pressure drop", "kPa", 0, [0, 50], "Engine", "Particulate Filter Pressure Drop"),
  obd("7C", "Particulate filter inlet temperature", "°C", 0, [0, 900], "Temperatures", "Particulate Filter Inlet Temp.", SLOW),
  obd("8B", "Next particulate filter cleaning", "%", 1, [0, 100], "Engine", "Next Particulate Filter Cleaning", RARE),
  obd("9B", "Diesel exhaust fluid level", "%", 1, [0, 100], "Vehicle", "Diesel Exhaust Fluid Level", RARE),
  obd("5B", "Hybrid battery charge", "%", 1, [0, 100], "Electrical", "Hybrid Battery Charge", SLOW),
  obd("B2", "Hybrid battery health", "%", 1, [0, 100], "Electrical", "Hybrid Battery Health", RARE),
  obd("70", "Boost pressure", "kPa", 0, [0, 300], "Fuel and air", "Boost Pressure"),
  car("transmission_temperature", "Transmission temperature", "°C", 0, [-40, 150], "Temperatures", SLOW),
  car("oil_pressure", "Oil pressure", "kPa", 0, [0, 700], "Engine"),
  car("gear_lever", "Gear lever", "", 0, [20, 25], "Transmission", { states: LEVER }),
  car("gear", "Gear", "", 0, [0, 25], "Transmission", { states: GEAR }),
  car("input_speed", "Transmission input speed", "RPM", 0, [0, 7000], "Transmission"),
  car("output_speed", "Transmission output speed", "RPM", 0, [0, 7000], "Transmission"),
  car("brake_pedal", "Brake pedal", "", 0, [0, 1], "Vehicle", { states: { 0: "Released", 1: "Pressed" } }),
  car("parking_brake", "Parking brake", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("steering_angle", "Steering wheel angle", "°", 0, [-540, 540], "Vehicle"),
  car("knock_retard", "Knock retard", "°", 1, [0, 20], "Engine"),
  car("cabin_temperature", "Cabin temperature", "°C", 0, [-40, 80], "Temperatures", SLOW),
  ...AT_EACH_WHEEL.map(([id, wheel]) => car(`tire_pressure_${id}`, `${wheel} tire pressure`, "kPa", 0, [0, 400], "Tires", RARE)),
  ...AT_EACH_WHEEL.map(([id, wheel]) => car(`tire_temperature_${id}`, `${wheel} tire temperature`, "°C", 0, [-40, 120], "Tires", RARE)),
  ...AT_EACH_WHEEL.map(([id, wheel]) => car(`wheel_speed_${id}`, `${wheel} wheel speed`, "km/h", 0, [0, 240], "Vehicle")),
  car("hybrid_battery_voltage", "Hybrid battery voltage", "V", 1, [0, 800], "Electrical"),
  car("hybrid_battery_current", "Hybrid battery current", "A", 1, [-400, 400], "Electrical"),
  car("hybrid_battery_temperature", "Hybrid battery temperature", "°C", 0, [-40, 80], "Temperatures", SLOW),
  car("lateral_g", "Lateral g-force", "G", 2, [-5, 5], "Vehicle"),
  car("longitudinal_g", "Longitudinal g-force", "G", 2, [-5, 5], "Vehicle"),
  car("yaw_rate", "Yaw rate", "°/s", 1, [-300, 300], "Vehicle"),
  car("cell_voltage_min", "Lowest cell voltage", "V", 3, [1, 6], "Electrical", SLOW),
  car("cell_voltage_max", "Highest cell voltage", "V", 3, [1, 6], "Electrical", SLOW),
  car("cell_voltage_avg", "Average cell voltage", "V", 3, [1, 6], "Electrical", SLOW),
  car("crashes_front", "Front crashes", "", 0, [0, 255], "Vehicle", RARE),
  car("crashes_rear", "Rear crashes", "", 0, [0, 255], "Vehicle", RARE),
  car("crashes_driver", "Driver-side crashes", "", 0, [0, 255], "Vehicle", RARE),
  car("crashes_passenger", "Passenger-side crashes", "", 0, [0, 255], "Vehicle", RARE),
  car("rollovers", "Rollovers", "", 0, [0, 255], "Vehicle", RARE),
  car("launch_count", "Launch control count", "", 0, [0, 1000000], "Vehicle", RARE),
  car("seatbelt_driver", "Driver seatbelt", "", 0, [0, 1], "Vehicle", { states: { 0: "Unbuckled", 1: "Buckled" } }),
  car("seatbelt_passenger", "Passenger seatbelt", "", 0, [0, 1], "Vehicle", { states: { 0: "Unbuckled", 1: "Buckled" } }),
  car("seatbelt_rear_left", "Rear left seatbelt", "", 0, [0, 1], "Vehicle", { states: { 0: "Unbuckled", 1: "Buckled" } }),
  car("seatbelt_rear_right", "Rear right seatbelt", "", 0, [0, 1], "Vehicle", { states: { 0: "Unbuckled", 1: "Buckled" } }),
  car("seatbelt_rear_centre", "Rear centre seatbelt", "", 0, [0, 1], "Vehicle", { states: { 0: "Unbuckled", 1: "Buckled" } }),
  car("door_driver", "Driver door", "", 0, [0, 1], "Vehicle", { states: { 0: "Closed", 1: "Open" } }),
  car("door_passenger", "Passenger door", "", 0, [0, 1], "Vehicle", { states: { 0: "Closed", 1: "Open" } }),
  car("door_rear_left", "Rear left door", "", 0, [0, 1], "Vehicle", { states: { 0: "Closed", 1: "Open" } }),
  car("door_rear_right", "Rear right door", "", 0, [0, 1], "Vehicle", { states: { 0: "Closed", 1: "Open" } }),
  car("high_beam", "High beam", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("defog", "Rear defogger", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("cruise_set_speed", "Cruise set speed", "km/h", 0, [0, 400], "Vehicle"),
  car("oil_distance", "Distance since oil change", "km", 0, [0, 100000], "Engine", RARE),
  car("distance_to_service", "Distance to next service", "km", 0, [0, 100000], "Vehicle", RARE),
  car("oil_life", "Oil life remaining", "%", 0, [0, 100], "Engine", RARE),
  car("days_to_service", "Days to next service", "", 0, [0, 3650], "Vehicle", RARE),
  car("ac", "Air conditioning", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("cruise_on", "Cruise control", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("turn_left", "Left turn signal", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("turn_right", "Right turn signal", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("hazards", "Hazard lights", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("brake_lights", "Brake lights", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("fog_rear", "Rear fog light", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("low_beam", "Low beam", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("dpf_regen_distance", "Distance since particulate filter regen", "km", 0, [0, 100000], "Engine", RARE),
  car("dpf_soot_load", "Particulate filter soot load", "g/L", 1, [0, 100], "Engine", SLOW),
  car("dpf_soot_level", "Particulate filter soot level", "%", 0, [0, 100], "Engine", SLOW),
  car("def_level", "DEF (AdBlue) level", "%", 0, [0, 100], "Engine", SLOW),
  car("drive_motor_temperature", "Drive motor temperature", "°C", 0, [-40, 200], "Temperatures", SLOW),
  car("inverter_temperature", "Inverter temperature", "°C", 0, [-40, 200], "Temperatures", SLOW),
  car("awd_duty", "AWD engagement", "%", 0, [0, 100], "Vehicle"),
  car("trunk", "Trunk", "", 0, [0, 1], "Vehicle", { states: { 0: "Closed", 1: "Open" } }),
  car("hood", "Hood", "", 0, [0, 1], "Vehicle", { states: { 0: "Closed", 1: "Open" } }),
  car("rear_window", "Rear window", "", 0, [0, 1], "Vehicle", { states: { 0: "Closed", 1: "Open" } }),
  car("hill_descent", "Hill descent control", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
  car("charge_port", "Charge port", "", 0, [0, 1], "Vehicle", { states: { 0: "Closed", 1: "Open" } }),
  car("egt", "Exhaust gas temperature", "°C", 0, [-40, 1000], "Temperatures"),
  car("clutch1_temperature", "Clutch 1 temperature", "°C", 0, [-40, 400], "Temperatures", SLOW),
  car("clutch2_temperature", "Clutch 2 temperature", "°C", 0, [-40, 400], "Temperatures", SLOW),
  car("brake_pressure", "Brake pressure", "kPa", 0, [0, 25000], "Vehicle"),
  car("aux_battery_soh", "12V battery health", "%", 0, [0, 100], "Electrical", RARE),
  car("drive_time_total", "Total drive time", "h", 0, [0, 1000000], "Vehicle", RARE),
  car("ready_on_time", "Ready-on time", "h", 0, [0, 1000000], "Vehicle", RARE),
  car("reverse_lights", "Reverse lights", "", 0, [0, 1], "Vehicle", { states: { 0: "Off", 1: "On" } }),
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
// By plain name too: that is what one filled by a maker reading goes by.
const byLegacy = new Map([
  ...SOURCES.map((source) => [source.name.toLowerCase(), source] as const),
  ...SOURCES.filter((s) => s.legacy).map((source) => [source.legacy!.toLowerCase(), source] as const),
]);

// This car's maker readings (makerSources.ts).
let makerById = new Map<string, SourceInfo>();
let makerByName = new Map<string, SourceInfo>();
export const makerSources = createStore({
  /** The ones worth offering: the car answered them, or they are on Live data. */
  offered: [] as SourceInfo[],
  /** Everything listed for this car, answered or not. */
  all: [] as SourceInfo[],
  /** The readings every car shares that this car's make can fill, and
   *  whether it can still be so after a check. Null: which car isn't known. */
  common: null as Map<string, boolean> | null,
});

/** Why a reading can't come from the car's make, or null when it may. */
export function notFromMaker(id: string): string | null {
  const { common } = makerSources.get();
  if (!common) return "OBDium doesn't know which car this is. Choose it on the Manufacturer PIDs page";
  if (!common.has(id)) return "OBDium knows no way to read it on this car";
  return common.get(id) ? null : "The car didn't answer it when it was checked";
}

export function setMakerSources(all: SourceInfo[], offered: Set<string>, common: Map<string, boolean> | null = null) {
  makerById = new Map(all.map((source) => [source.id, source]));
  makerByName = new Map(all.map((source) => [source.name.toLowerCase(), source]));
  makerSources.set({ all, common, offered: all.filter((source) => offered.has(source.id)) });
}

// Readings in the open recording that this car doesn't have.
let recordedById = new Map<string, SourceInfo>();

export function setRecordedSources(all: { id: string; name: string; unit: string; samples: readonly { v: number | null }[]; states?: Record<string, string> }[]) {
  recordedById = new Map();
  for (const { id, name, unit, samples, states } of all) {
    if (byId.has(id)) continue;
    let low = Infinity;
    let high = -Infinity;
    let decimals = 0;
    for (const { v } of samples) {
      if (v === null) continue;
      low = Math.min(low, v);
      high = Math.max(high, v);
      decimals = Math.max(decimals, Math.min(3, (String(v).split(".")[1] ?? "").length));
    }
    recordedById.set(id, {
      id,
      name,
      technical: "",
      kind: "number",
      unit,
      decimals,
      range: low < high ? [low, high] : [0, 100],
      requires: "vehicle",
      provenance: "measured",
      interval: 1000,
      legacy: name,
      category: "Vehicle",
      states,
    });
  }
}

/** The open recording's readings that aren't standard ones. */
export const recordedSources = () => [...recordedById.values()];

export const sourceInfo = (id: string) => byId.get(id) ?? makerById.get(id) ?? recordedById.get(id);
export const sourceForLegacy = (name: string) => byLegacy.get(name.trim().toLowerCase()) ?? makerByName.get(name.trim().toLowerCase());

/** Decimals worth showing in a unit bigger than the standard one: 1 psi is
 *  7 kPa, so whole psi would hide most changes. */
const FINER: Record<string, number> = { psi: 1, "gal/h": 2 };
export const decimalsOf = (source: SourceInfo, unit: string) => (unit === source.unit ? source.decimals : Math.max(source.decimals, FINER[unit] ?? 0));

/** A value at the source's precision in the unit shown: 12.62 V, never 13.
 *  `precision` can ask for fewer decimals, never more than it has. */
export function formatValue(source: SourceInfo, value: number, unit: string, precision?: number) {
  const most = decimalsOf(source, unit);
  const decimals = Math.min(precision ?? most, most);
  if (source.states) return source.states[value] ?? String(value);
  return value.toLocaleString(undefined, {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
}
