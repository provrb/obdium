// What Quick scan makes of what it read: what needs a look, what changed since
// the last check of the same car, and the report. Nothing here asks the car.
//
// Values are kept in standard units (km, °C, kPa) and converted when shown,
// so checks made with other units chosen can be compared.

import { preferredUnit, toShown } from "../../prototype/space/units";
import { statusOf, type Test } from "../state/readiness";
import type { UnitPreferences } from "../state/settings";
import type { ScreenId } from "../state/ui";
import { inChosenUnits, limitsText, misfires, resultText, testTitle, type MonitorTest } from "./testResults";

export interface CheckCode {
  name: string;
  status: string;
  title: string;
}

export interface CheckValue {
  id: string;
  name: string;
  value: number;
  unit: string;
}

export interface Odometer {
  /** Null: the standard reading, not one computer's own. */
  computer: string | null;
  km: number;
  /** Known for this model. Otherwise OBDium may be reading it wrong. */
  sure: boolean;
}

export interface ComputerFaults {
  computer: string;
  faults: string[];
}

/** One finished check. A part is null when the car didn't answer for it. */
export interface CarCheckResult {
  at: number;
  /** "2013 Volkswagen Golf", where the VIN said. */
  car: string | null;
  vin: string | null;
  demo: boolean;
  /** Ended before everything was read. */
  stopped: boolean;
  codes: CheckCode[] | null;
  light: boolean | null;
  readiness: Test[] | null;
  tests: MonitorTest[] | null;
  values: CheckValue[] | null;
  odometers: Odometer[];
  /** From each computer that says, besides the codes every car shares. */
  faults: ComputerFaults[];
  changes: Change[];
  /** When the check it was compared with was made. */
  comparedWith: number | null;
}

export interface Finding {
  /** "problem" needs a look. "note" is good to know. */
  level: "problem" | "note";
  text: string;
  why?: string;
  /** The page with the whole story. */
  screen?: ScreenId;
  /** The row of the homepage it belongs to, where there is no such page. */
  part?: Part;
}

export type Part = "mileage" | "battery" | "tires" | "service";

export interface Change {
  kind: "worse" | "better" | "same";
  text: string;
  /** A trouble code that is new (worse) or gone (better). */
  code?: string;
  /** How far it was driven, in km. */
  driven?: number;
}

export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const list = (names: string[]) => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : (names[0] ?? ""));

export const valueOf = (check: CarCheckResult, id: string) => check.values?.find((one) => one.id === id)?.value ?? null;

const DECIMALS: Record<string, number> = { V: 1, psi: 1 };

/** A value in the units chosen in Preferences: "143,201 km". */
export function shown(value: number, standard: string, units: UnitPreferences) {
  const unit = preferredUnit(standard, units);
  const digits = DECIMALS[unit] ?? 0;
  const text = toShown(value, standard, unit).toLocaleString(undefined, { minimumFractionDigits: digits, maximumFractionDigits: digits });
  return unit === "%" ? `${text}%` : unit ? `${text} ${unit}` : text;
}

// ------------------------------------------------------------------ rows

/** The readings with a row of their own, in order, in words for this page. */
const ROWS: [id: string, name: string][] = [
  ["obd.01.42", "Battery voltage"],
  ["adapter.voltage", "Battery voltage, at the plug"],
  ["car.aux_battery_soh", "Battery health"],
  ["obd.01.B2", "Hybrid battery health"],
  ["obd.01.05", "Coolant temperature"],
  ["obd.01.5C", "Oil temperature"],
  ["car.transmission_temperature", "Transmission temperature"],
  ["car.oil_life", "Oil life left"],
  ["car.oil_distance", "Distance on this oil"],
  ["car.distance_to_service", "Distance to the next service"],
  ["car.days_to_service", "Days to the next service"],
  ["car.dpf_soot_load", "Particulate filter soot"],
  ["car.def_level", "Diesel exhaust fluid"],
  ["car.tire_pressure_fl", "Front left tire"],
  ["car.tire_pressure_fr", "Front right tire"],
  ["car.tire_pressure_rl", "Rear left tire"],
  ["car.tire_pressure_rr", "Rear right tire"],
  ["obd.01.31", "Distance since codes were cleared"],
  ["obd.01.21", "Distance with the check engine light on"],
];

/** Only what this car has: a missing one gets no row. */
export function readingRows(check: CarCheckResult, units: UnitPreferences) {
  return ROWS.flatMap(([id, name]) => {
    const found = check.values?.find((one) => one.id === id);
    // Nothing to say when the light has never been on.
    if (!found || (id === "obd.01.21" && found.value === 0)) return [];
    const days = id === "car.days_to_service";
    return [{ id, name, value: days ? plural(Math.round(found.value), "day") : shown(found.value, found.unit, units) }];
  });
}

// --------------------------------------------------------------- mileage

/** The mileage to go by: the standard one, or the surest computer's. */
export function mileage(check: CarCheckResult): number | null {
  return (check.odometers.find((one) => one.sure) ?? check.odometers[0])?.km ?? null;
}

/** Computers count in steps of their own, and one can lag a little. */
const apart = (a: number, b: number) => Math.abs(a - b) > Math.max(300, 0.02 * Math.max(a, b));

/** Whether computers OBDium reads for certain keep different mileages. */
export function mileageDiffers(check: CarCheckResult) {
  const sure = check.odometers.filter((one) => one.sure);
  return sure.some((one) => apart(one.km, sure[0].km));
}

// -------------------------------------------------------------- findings

/** A few misfires happen on healthy engines, so those aren't pointed out. */
export const MISFIRES = 10;
/** kPa. 180 is 26 psi, too low for about any car. */
const TIRE_LOW = 180;
/** How far one tire may be under the other on its axle. */
const TIRE_UNEVEN = 0.85;
const RECENTLY_KM = 80;

export function findings(check: CarCheckResult, units: UnitPreferences): Finding[] {
  const found: Finding[] = [];
  const problem = (text: string, why?: string, screen?: ScreenId) => found.push({ level: "problem", text, why, screen });
  const about = (part: Part, text: string, why?: string) => found.push({ level: "problem", text, why, part });
  const note = (text: string, why?: string, screen?: ScreenId) => found.push({ level: "note", text, why, screen });
  const value = (id: string) => valueOf(check, id);

  const by = (status: string) => (check.codes ?? []).filter((code) => code.status === status).map((code) => code.name);
  const [stored, pending] = [by("STORED"), by("PENDING")];
  const permanent = by("PERMANENT").filter((name) => !stored.includes(name));
  // The light and the codes behind it are one thing to look at, not two.
  const titled = (check.codes ?? []).filter((code) => code.status === "STORED").map((code) => `${code.name} ${code.title}`.trim());
  const behind = stored.length === 0 ? undefined : stored.length > 2 ? list(stored) : titled.join(" · ");
  if (check.light) problem("The check engine light is on", behind, "view-dtcs");
  else if (stored.length) problem(plural(stored.length, "stored trouble code"), behind, "view-dtcs");
  if (pending.length) note(plural(pending.length, "pending trouble code"), `${list(pending)}. Seen, but not confirmed yet.`, "view-dtcs");
  if (permanent.length) note(plural(permanent.length, "permanent trouble code"), `${list(permanent)}. The car clears these itself, once its test passes.`, "view-dtcs");

  const faulty = check.faults.filter((one) => one.faults.length > 0);
  if (faulty.length) problem(`Faults stored in ${plural(faulty.length, "other module")}`, list(faulty.map((one) => one.computer)), "computers");

  const failed = (check.tests ?? []).filter((test) => test.outcome === "failed");
  if (failed.length) problem(`${plural(failed.length, "self-test result")} outside the limits`, list(failed.map((test) => test.monitor)), "monitor-tests");
  for (const row of misfires(check.tests ?? [])) {
    if (row.label === "All" || (row.latest ?? 0) < MISFIRES) continue;
    problem(`Cylinder ${row.label} misfired ${row.latest} times`, "On this drive or the last one.", "monitor-tests");
  }

  if (mileageDiffers(check)) about("mileage", "The car's modules don't agree on the mileage", "A part may have been replaced, or the mileage changed.");

  const running = (value("obd.01.0C") ?? 0) > 0;
  const volts = value("obd.01.42") ?? value("adapter.voltage");
  if (volts !== null && !running && volts < 12) about("battery", `The battery is low: ${shown(volts, "V", units)}`, "With the engine off, a charged one is at about 12.6 V.");
  if (volts !== null && running && volts < 12.2) about("battery", `The battery may not be charging: ${shown(volts, "V", units)}`, "That is low with the engine running.");
  if (volts !== null && volts > 15.5 && volts < 18) about("battery", `The battery voltage is high: ${shown(volts, "V", units)}`, "Something may be wrong with the charging.");

  const coolant = value("obd.01.05");
  if (coolant !== null && coolant >= 120) about("battery", `The engine is very hot: ${shown(coolant, "°C", units)}`, "Turn it off and let it cool down.");
  const transmission = value("car.transmission_temperature");
  if (transmission !== null && transmission >= 130) about("battery", `The transmission is very hot: ${shown(transmission, "°C", units)}`, "Give it a break before driving on.");

  for (const [left, right, axle] of [["fl", "fr", "Front"], ["rl", "rr", "Rear"]]) {
    const pair = [value(`car.tire_pressure_${left}`), value(`car.tire_pressure_${right}`)];
    pair.forEach((own, side) => {
      const other = pair[1 - side];
      if (own === null || (own >= TIRE_LOW && (other === null || own >= other * TIRE_UNEVEN))) return;
      about("tires", `${axle} ${side ? "right" : "left"} tire is low: ${shown(own, "kPa", units)}`, "Compare it with the sticker in the driver's door.");
    });
  }

  const oil = value("car.oil_life");
  if (oil !== null && oil <= 10) about("service", `Oil change due: ${shown(oil, "%", units)} left`);
  const [distance, days] = [value("car.distance_to_service"), value("car.days_to_service")];
  if (distance === 0 || days === 0) about("service", "Service is due");
  const def = value("car.def_level");
  if (def !== null && def <= 10) about("service", `Diesel exhaust fluid is low: ${shown(def, "%", units)}`);

  const waiting = (check.readiness ?? []).filter((test) => statusOf(test) === "not-ready");
  if (waiting.length) {
    note(`${plural(waiting.length, "emissions self-test")} not finished`, `${list(waiting.map((test) => test.name))}. An inspection can fail until they are.`, "readiness-tests");
  }
  const cleared = value("obd.01.31");
  if (cleared !== null && cleared < RECENTLY_KM) {
    note(`Codes were cleared ${shown(cleared, "km", units)} ago`, "A fault that is still there may not have shown up again yet.", "view-dtcs");
  }
  return found.sort((a, b) => Number(a.level === "note") - Number(b.level === "note"));
}

/** What the car didn't answer for, so nobody takes it for all clear. */
export function unread(check: CarCheckResult): string[] {
  return [
    check.codes === null && "trouble codes",
    check.readiness === null && "readiness",
    check.tests === null && "misfires and self-tests",
    check.values === null && "mileage and other readings",
  ].filter((part) => part !== false);
}

export function verdict(check: CarCheckResult, all: Finding[]): string {
  const problems = all.filter((one) => one.level === "problem").length;
  if (problems) return `${plural(problems, "thing needs", "things need")} a look`;
  if (check.codes === null) return "Couldn't read the trouble codes";
  if (all.length) return `Nothing urgent. ${plural(all.length, "thing")} to know.`;
  return unread(check).length || check.stopped ? "Nothing stood out in what was read" : "Nothing stood out";
}

// --------------------------------------------------------------- changes

/** What is new and what is gone. A part missing in either check is left
 *  out: not having read it says nothing. */
export function changesSince(before: CarCheckResult, now: CarCheckResult, units: UnitPreferences): Change[] {
  const changes: Change[] = [];
  const compare = (was: string[], is: string[], added: string, gone: string, codes = false) => {
    for (const one of new Set(is)) if (!was.includes(one)) changes.push({ kind: "worse", text: `${added}: ${one}`, ...(codes && { code: one }) });
    for (const one of new Set(was)) if (!is.includes(one)) changes.push({ kind: "better", text: `${gone}: ${one}`, ...(codes && { code: one }) });
  };

  if (before.light !== null && now.light !== null && before.light !== now.light) {
    changes.push(now.light ? { kind: "worse", text: "The check engine light came on" } : { kind: "better", text: "The check engine light went off" });
  }
  if (before.codes && now.codes) {
    compare(before.codes.map((code) => code.name), now.codes.map((code) => code.name), "New code", "Code gone", true);
    for (const code of now.codes.filter((one) => one.status === "STORED")) {
      const was = before.codes.filter((one) => one.name === code.name).map((one) => one.status);
      if (was.length && !was.includes("STORED") && was.includes("PENDING")) changes.push({ kind: "worse", text: `${code.name} is now confirmed` });
    }
  }
  // Only computers that answered both times. Which fault, not how it stands.
  for (const computer of now.faults) {
    const was = before.faults.find((one) => one.computer === computer.computer);
    if (!was) continue;
    const names = (faults: string[]) => faults.map((fault) => `${computer.computer} ${fault.split(" · ")[0]}`);
    compare(names(was.faults), names(computer.faults), "New fault", "Fault gone");
  }
  if (before.tests && now.tests) {
    // One that hasn't run this time hasn't passed either.
    const failed = (tests: MonitorTest[]) => tests.filter((test) => test.outcome === "failed").map(testTitle);
    const passed = now.tests.filter((test) => test.outcome === "passed").map(testTitle);
    const [was, is] = [failed(before.tests), failed(now.tests)];
    compare(was.filter((title) => is.includes(title) || passed.includes(title)), is, "Now outside the limits", "Back within the limits");
  }
  if (before.readiness && now.readiness) {
    const status = new Map(before.readiness.map((test) => [test.name, statusOf(test)]));
    for (const test of now.readiness) {
      const [was, is] = [status.get(test.name), statusOf(test)];
      if (was === "not-ready" && is === "ready") changes.push({ kind: "better", text: `${test.name} self-test finished` });
      if (was === "ready" && is === "not-ready") changes.push({ kind: "worse", text: `${test.name} self-test has to run again` });
    }
  }
  const [was, is] = [mileage(before), mileage(now)];
  if (was !== null && is !== null && is - was >= 1) changes.push({ kind: "same", text: `Driven ${shown(is - was, "km", units)}`, driven: is - was });
  if (was !== null && is !== null && was > is && apart(was, is)) changes.push({ kind: "worse", text: `The mileage went down by ${shown(was - is, "km", units)}` });
  return changes;
}

// ---------------------------------------------------------------- report

export const when = (at: number) => new Date(at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

/** Which computer keeps a mileage. */
export const odometerName = (one: Odometer) => one.computer ?? "Standard reading";

/** Plain text, for a mechanic. Without the VIN. */
export function carCheckReport(check: CarCheckResult, units: UnitPreferences): string {
  const lines = ["OBDium quick scan"];
  const section = (title: string) => lines.push("", title.toUpperCase(), "-".repeat(title.length));
  const row = (name: string, value: string) => lines.push(`${name.padEnd(42)}${value}`);

  if (check.car) lines.push(`Vehicle: ${check.car}`);
  lines.push(`Scanned: ${when(check.at)}`);
  if (check.demo) lines.push("Demo mode: recorded example data, not a car.");
  if (check.stopped) lines.push("This scan ended early, so parts of it are missing.");
  if (unread(check).length) lines.push(`Not read: ${unread(check).join(", ")}`);

  const all = findings(check, units);
  section("Summary");
  lines.push(verdict(check, all));
  for (const one of all) lines.push(`- ${one.text}${one.why ? ` (${one.why.replace(/\.$/, "")})` : ""}`);

  if (check.comparedWith !== null) {
    section(`Since the scan of ${when(check.comparedWith)}`);
    if (!check.changes.length) lines.push("Nothing changed.");
    for (const change of check.changes) lines.push(`- ${change.text}`);
  }
  if (check.codes) {
    section("Trouble codes");
    if (!check.codes.length) lines.push("None");
    for (const code of check.codes) lines.push(`${code.name}  ${code.status.toLowerCase().padEnd(10)} ${code.title}`);
  }
  if (check.faults.length) {
    section("Faults in other modules");
    for (const one of check.faults) {
      if (!one.faults.length) lines.push(`${one.computer}: none`);
      else lines.push(`${one.computer}:`, ...one.faults.map((fault) => `  ${fault}`));
    }
  }
  const has = (check.readiness ?? []).filter((test) => test.available);
  if (has.length) {
    section("Emissions readiness");
    for (const test of has) row(test.name, test.complete ? "Ready" : "Not ready");
  }
  const tests = (check.tests ?? []).map((test) => inChosenUnits(test, units));
  const failed = tests.filter((test) => test.outcome === "failed");
  if (tests.length) {
    section("Misfires & self-tests");
    lines.push(`${plural(failed.length, "result")} outside the limits, of ${tests.filter((test) => test.outcome !== "not-run").length}`);
    for (const test of failed) lines.push(`- ${testTitle(test)}: ${resultText(test)}, allowed: ${limitsText(test)}`);
    for (const one of misfires(tests)) row(one.label === "All" ? "Misfires, all cylinders" : `Misfires, cylinder ${one.label}`, String(one.latest ?? "not reported"));
  }
  if (check.odometers.length) {
    section("Mileage");
    for (const one of check.odometers) row(odometerName(one), shown(one.km, "km", units) + (one.sure ? "" : " (may be read wrong)"));
  }
  const rows = readingRows(check, units);
  if (rows.length) {
    section("Readings");
    for (const one of rows) row(one.name, one.value);
  }
  lines.push("", "Made with OBDium.");
  return `${lines.join("\n")}\n`;
}
