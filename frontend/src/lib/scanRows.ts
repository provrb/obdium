// One scan as the homepage lists it: a row for each part the car answered
// for, with all of what was found inside. A part it didn't answer for gets no
// row, and is never called fine.

import { statusOf } from "../state/readiness";
import type { UnitPreferences } from "../state/settings";
import type { ScreenId } from "../state/ui";
import { findings, MISFIRES, mileage, odometerName, plural, readingRows, shown, type CarCheckResult, type Part } from "./carCheck";
import { inChosenUnits, limitsText, misfires, resultText, testTitle } from "./testResults";

type Line = [name: string, say: string, more?: string];

export interface ScanRow {
  id: "codes" | "tests" | "modules" | "readiness" | "changes" | Part;
  name: string;
  say: string;
  more?: string;
  lines: Line[];
  /** The panel with the whole story. */
  screen?: ScreenId;
}

const midnight = () => new Date().setHours(0, 0, 0, 0);
function yesterday() {
  // Not 24 hours back: some days have 23 or 25.
  const day = new Date(midnight());
  return day.setDate(day.getDate() - 1);
}
const time = (at: number) => new Date(at).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });

/** "December 3", and the year where it isn't this one. */
function date(at: number) {
  const day = new Date(at);
  return day.toLocaleDateString("en-US", { day: "numeric", month: "long", year: day.getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
}

/** What each scan is called in the list: "Today, 8:30 AM", "December 3". */
export function scanNames(scans: { at: number }[]): string[] {
  const days = scans.map(({ at }) => date(at));
  return scans.map(({ at }, i) => {
    if (at >= midnight()) return `Today, ${time(at)}`;
    if (at >= yesterday()) return `Yesterday, ${time(at)}`;
    return days.indexOf(days[i]) === days.lastIndexOf(days[i]) ? days[i] : `${days[i]}, ${time(at)}`;
  });
}

/** When a scan was, inside a sentence: "Last scan yesterday". */
export const dayOf = (at: number) => (at >= midnight() ? "today" : at >= yesterday() ? "yesterday" : date(at));
const since = (at: number) => (at >= midnight() ? "since the last scan" : `since ${dayOf(at)}`);

const isAre = (names: string[], what: string) => `${names.join(" and ")} ${names.length > 1 ? "are" : "is"} ${what}`;
const codesThat = (check: CarCheckResult, kind: "worse" | "better") => check.changes.flatMap((one) => (one.code && one.kind === kind ? [one.code] : []));

/** What changed since the scan before, in a few words. */
export function news(check: CarCheckResult): string {
  if (check.stopped) return "Scan stopped early";
  if (check.comparedWith === null) return "First scan";
  const when = since(check.comparedWith);
  const [fresh, gone] = [codesThat(check, "worse"), codesThat(check, "better")];
  if (fresh.length) return `${fresh.length > 2 ? `${fresh.length} codes are new` : isAre(fresh, "new")} ${when}`;
  if (gone.length) return `${gone.length > 2 ? `${gone.length} codes are gone` : isAre(gone, "gone")} ${when}`;
  const count = check.changes.filter((one) => one.kind !== "same").length;
  return count ? `${plural(count, "change")} ${when}` : `Nothing new ${when}`;
}

const lower = (text: string) => text.charAt(0).toLowerCase() + text.slice(1);

function codesRow(check: CarCheckResult, units: UnitPreferences): ScanRow | null {
  if (!check.codes) return null;
  const { codes } = check;
  const of = (status: string) => codes.filter((code) => code.status === status);
  const stored = of("STORED");
  // A permanent copy of a stored code is the same code.
  const permanent = of("PERMANENT").filter((code) => !stored.some((one) => one.name === code.name));
  const groups = [[stored, "stored"], [of("PENDING"), "pending"], [permanent, "permanent"]] as const;
  const first = groups.flatMap(([group]) => group)[0];
  const [fresh, gone] = [codesThat(check, "worse"), codesThat(check, "better")];
  const distance = (id: string) => readingRows(check, units).find((one) => one.id === id)?.value;
  const [cleared, lit] = CODE_DISTANCES.map(distance);
  return {
    id: "codes",
    name: "Trouble codes",
    say: first ? groups.flatMap(([group, name]) => (group.length ? [`${group.length} ${name}`] : [])).join(", ") : "No codes",
    more: fresh.length ? isAre(fresh, "new") : gone.length ? isAre(gone, "gone") : first && `${first.name} ${first.title}`,
    lines: [
      ...(codes.length ? codes.map((code): Line => [code.name, code.title, code.status.charAt(0) + code.status.slice(1).toLowerCase()]) : [["Codes", "None stored or pending"] as Line]),
      ...(check.light === null ? [] : [["Check engine light", check.light ? "On" : "Off"] as Line]),
      ...(lit ? [["Driven with it on", lit] as Line] : []),
      ...(cleared ? [["Codes last cleared", `${cleared} ago`] as Line] : []),
    ],
    screen: "view-dtcs",
  };
}

function testsRow(check: CarCheckResult, units: UnitPreferences): ScanRow | null {
  if (!check.tests) return null;
  const row = { id: "tests", name: "Misfires & self-tests", screen: "monitor-tests" } as const;
  if (!check.tests.length) return { ...row, say: check.demo ? "None in the demo recording" : "This car doesn't share them", lines: [] };

  const tests = check.tests.map((test) => inChosenUnits(test, units));
  const ran = tests.filter((test) => test.outcome !== "not-run" && test.cylinder === null);
  const passed = ran.filter((test) => test.outcome === "passed").length;
  const failed = tests.filter((test) => test.outcome === "failed");
  const counts = misfires(tests);
  const cylinders = counts.filter((one) => one.label !== "All");
  const bad = cylinders.filter((one) => (one.latest ?? 0) >= MISFIRES);
  const known = cylinders.flatMap((one) => one.latest ?? []);
  const total = counts.find((one) => one.label === "All")?.latest ?? (known.length ? known.reduce((a, b) => a + b) : null);
  const count = total === null ? null : total ? plural(total, "misfire") : "No misfires";
  const all = failed.length ? null : ran.length ? "All tests passed" : null;

  let [say, more]: [string, string | undefined] = ["No results yet", undefined];
  if (bad.length === 1) [say, more] = [`Cylinder ${bad[0].label} misfired`, plural(bad[0].latest!, "time")];
  else if (bad.length) [say, more] = [`${bad.length} cylinders misfired`, bad.map((one) => one.label).join(", ")];
  else if (failed.length) [say, more] = [`${plural(failed.length, "test")} failed`, [...new Set(failed.map((test) => test.monitor))].join(", ")];
  else if (count ?? all) [say, more] = [(count ?? all)!, count ? (all ?? undefined) : undefined];

  return {
    ...row,
    say,
    more,
    lines: [
      ...counts.map((one): Line => [one.label === "All" ? "All cylinders" : `Cylinder ${one.label}`, one.latest === null ? "Not reported" : one.latest ? plural(one.latest, "misfire") : "No misfires"]),
      ...failed.map((test): Line => [testTitle(test), "Failed", `${resultText(test)}, allowed: ${lower(limitsText(test))}`]),
      ...(ran.length ? [["Self-tests passed", `${passed} of ${ran.length}`] as Line] : []),
    ],
  };
}

function modulesRow(check: CarCheckResult): ScanRow | null {
  if (!check.faults.length) return null;
  const faulty = check.faults.filter((one) => one.faults.length > 0);
  const clean = check.faults.filter((one) => one.faults.length === 0).map((one) => one.computer);
  return {
    id: "modules",
    name: "Control modules",
    say: faulty.length ? `Faults in ${faulty.length} of ${check.faults.length}` : "No faults",
    more: faulty.length ? faulty.map((one) => one.computer).join(", ") : `${plural(check.faults.length, "module")} read`,
    lines: [
      ...faulty.flatMap((one) => one.faults.map((fault, i): Line => [i ? "" : one.computer, fault])),
      ...(clean.length ? [["No faults", clean.join(", ")] as Line] : []),
    ],
    screen: "computers",
  };
}

function readinessRow(check: CarCheckResult): ScanRow | null {
  const has = (check.readiness ?? []).filter((test) => test.available);
  if (!has.length) return null;
  const waiting = has.filter((test) => statusOf(test) === "not-ready");
  const [next] = waiting;
  return {
    id: "readiness",
    name: "Emissions readiness",
    say: next ? `${has.length - waiting.length} of ${has.length} ready` : "Ready",
    more: next ? `${next.name}${waiting.length > 1 ? ` and ${waiting.length - 1} more` : ""} left` : `All ${has.length} monitors`,
    lines: has.map((test) => [test.name, statusOf(test) === "not-ready" ? "Not finished" : "Ready"]),
    screen: "readiness-tests",
  };
}

const CODE_DISTANCES = ["obd.01.31", "obd.01.21"];
const TIRES = /tire/;
const SERVICE = /oil_life|oil_distance|service|dpf|def_level/;

export function scanRows(check: CarCheckResult, units: UnitPreferences): ScanRow[] {
  const problems = findings(check, units).filter((one) => one.level === "problem");
  /** What stands out comes first in its row, and why is inside. */
  const row = (id: Part, name: string, say: string, more: string | undefined, lines: Line[], screen?: ScreenId): ScanRow => {
    const own = problems.filter((one) => one.part === id);
    return {
      id,
      name,
      say: own[0]?.text ?? say,
      more: own.length > 1 ? `and ${own.length - 1} more` : own.length ? undefined : more,
      // The row says one already: only why is left to add.
      lines: [...lines, ...(own.length === 1 ? (own[0].why ? [["", own[0].why] as Line] : []) : own.map((one): Line => ["", one.text, one.why]))],
      screen,
    };
  };

  const values = readingRows(check, units).filter((one) => !CODE_DISTANCES.includes(one.id));
  const tires = values.filter((one) => TIRES.test(one.id));
  const service = values.filter((one) => SERVICE.test(one.id));
  const battery = values.filter((one) => !tires.includes(one) && !service.includes(one));
  const lines = (rows: typeof values) => rows.map((one): Line => [one.name, one.value]);
  const main = ["obd.01.42", "adapter.voltage", "obd.01.05"].flatMap((id) => battery.find((one) => one.id === id) ?? []);

  const km = mileage(check);
  const driven = check.changes.find((one) => one.driven !== undefined)?.driven;
  const real = check.changes.some((one) => one.kind !== "same");

  const rows: (ScanRow | null)[] = [
    codesRow(check, units),
    testsRow(check, units),
    modulesRow(check),
    readinessRow(check),
    km === null
      ? null
      : row(
          "mileage",
          "Mileage",
          shown(km, "km", units),
          driven === undefined || check.comparedWith === null ? undefined : `${shown(driven, "km", units)} ${since(check.comparedWith)}`,
          check.odometers.map((one) => [odometerName(one), shown(one.km, "km", units), one.sure ? undefined : "May be read wrong"]),
        ),
    battery.length
      ? main.length
        ? row("battery", "Battery & temperatures", main.slice(0, 2).map((one) => one.value).join(", "), undefined, lines(battery), "dashboard")
        : row("battery", "Battery & temperatures", battery[0].value, battery[0].name, lines(battery), "dashboard")
      : null,
    // The unit once, after the last: "235, 232, 230, 228 kPa".
    tires.length ? row("tires", "Tires", tires.map((one, i) => (i < tires.length - 1 ? one.value.replace(/ \D+$/, "") : one.value)).join(", "), undefined, lines(tires), "dashboard") : null,
    service.length ? row("service", "Service", service[0].value, service[0].name, lines(service), "dashboard") : null,
    check.comparedWith !== null && real
      ? {
          id: "changes",
          name: "What changed",
          say: plural(check.changes.filter((one) => one.kind !== "same").length, "change"),
          more: since(check.comparedWith),
          lines: check.changes.map((one, i): Line => [i ? "" : scanNames([{ at: check.comparedWith! }])[0], one.text]),
        }
      : null,
  ];
  return rows.filter((one) => one !== null);
}
