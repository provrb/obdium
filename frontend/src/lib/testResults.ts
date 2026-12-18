// How the results of the car's own tests (service 06) are worded and sorted.
// The numbers come from backend/src/mid.rs.

export type Outcome = "passed" | "failed" | "not-run";

export interface MonitorTest {
  ecu: string;
  monitorId: number;
  testId: number;
  monitor: string;
  /** Empty when the maker numbered the test itself. */
  test: string;
  value: number;
  /** `null` where there is no limit. */
  min: number | null;
  max: number | null;
  unit: string;
  decimals: number;
  outcome: Outcome;
  /** For misfire counts: the cylinder, 0 for all together. */
  cylinder: number | null;
}

export const OUTCOME_TEXT: Record<Outcome, string> = {
  passed: "Passed",
  failed: "Failed",
  "not-run": "Not run yet",
};

const hex = (id: number) => id.toString(16).toUpperCase().padStart(2, "0");

export const testTitle = (t: MonitorTest) => `${t.monitor}: ${t.test || `maker's test ${hex(t.testId)}`}`;

function amount(value: number, t: MonitorTest) {
  const text = value.toFixed(t.decimals);
  return Number(text) === 0 ? (0).toFixed(t.decimals) : text;
}
const withUnit = (text: string, unit: string) => (unit === "" ? text : unit === "%" || unit === "°" ? text + unit : `${text} ${unit}`);

export const resultText = (t: MonitorTest) => (t.outcome === "not-run" ? "None" : withUnit(amount(t.value, t), t.unit));

export function limitsText(t: MonitorTest) {
  if (t.outcome === "not-run") return "None";
  if (t.min !== null && t.max !== null) return withUnit(`${amount(t.min, t)} to ${amount(t.max, t)}`, t.unit);
  if (t.max !== null) return `Up to ${withUnit(amount(t.max, t), t.unit)}`;
  if (t.min !== null) return `At least ${withUnit(amount(t.min, t), t.unit)}`;
  return "No limit";
}

/** Failed first, then what ran, then what has not. */
export function sortTests(tests: MonitorTest[]) {
  const order: Record<Outcome, number> = { failed: 0, passed: 1, "not-run": 2 };
  return [...tests].sort((a, b) => order[a.outcome] - order[b.outcome] || a.monitorId - b.monitorId || a.testId - b.testId);
}

export interface MisfireRow {
  label: string;
  latest: number | null;
  average: number | null;
}

/** One row per cylinder. `null` is a count the car did not send, which is
 * not the same as none. */
export function misfires(tests: MonitorTest[]): MisfireRow[] {
  const rows = new Map<number, MisfireRow>();
  for (const t of tests) {
    if (t.cylinder === null) continue;
    const row = rows.get(t.cylinder) ?? { label: t.cylinder === 0 ? "All" : String(t.cylinder), latest: null, average: null };
    // Two computers may both count; the higher one is the one to know about.
    if (t.testId === 0x0c) row.latest = Math.max(row.latest ?? 0, t.value);
    if (t.testId === 0x0b) row.average = Math.max(row.average ?? 0, t.value);
    rows.set(t.cylinder, row);
  }
  return [...rows].sort(([a], [b]) => (a || 99) - (b || 99)).map(([, row]) => row);
}
