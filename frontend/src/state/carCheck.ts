// Quick scan: everything the separate pages read, asked one after the other,
// and shown together on the homepage. A convenience: it asks the way those
// pages do, so they are filled in too, and it only reads.
//
// The result stays after disconnecting, and the last ones of each car are
// kept on this computer, by VIN, to look back at and to say what changed.

import { changesSince, carCheckReport, type CarCheckResult, type CheckValue, type ComputerFaults, type Odometer } from "../lib/carCheck";
import { saveFile } from "../lib/saveFile";
import { createStore, type Store } from "../lib/store";
import { emit, listen } from "../tauri";
import { computerName } from "./computers";
import { connection, vehicle } from "./connection";
import { byStatusThenCode, carName, codeTitle, dtcs, scan } from "./dtcs";
import { maker } from "./maker";
import { monitorTests, refreshMonitorTests } from "./monitorTests";
import { notify } from "./notifications";
import { readiness, readTests } from "./readiness";
import { graphReadings } from "./readings";
import { settings } from "./settings";
import { goToScreen, ui } from "./ui";

export const STEPS = [
  { id: "codes", name: "Trouble codes" },
  { id: "readiness", name: "Emissions readiness" },
  { id: "tests", name: "Misfires and self-tests" },
  { id: "readings", name: "Mileage, battery, tires and other modules" },
] as const;
export type StepId = (typeof STEPS)[number]["id"];
export type StepState = "waiting" | "running" | "done" | "no-answer";

export interface Running {
  steps: Record<StepId, StepState>;
  /** How far the last step is: it asks many small things. */
  done: number;
  total: number;
  stopping: boolean;
}

// ------------------------------------------------------------------ saved

const KEY = "obdium.carChecks";
/** Together they stay well under what the browser part may store. */
const KEPT = 60;
const KEPT_PER_CAR = 15;

type History = Record<string, CarCheckResult[]>;

const usable = (one: Partial<CarCheckResult> | null) =>
  typeof one?.at === "number" && Array.isArray(one.odometers) && Array.isArray(one.faults) && Array.isArray(one.changes);

function load(): History {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    if (saved && typeof saved === "object" && !Array.isArray(saved)) {
      return Object.fromEntries(
        Object.entries(saved)
          .map(([vin, scans]) => [vin, Array.isArray(scans) ? scans.filter(usable) : []] as const)
          .filter(([, scans]) => scans.length > 0),
      );
    }
  } catch {
    // Starts empty.
  }
  return {};
}

export const carCheck = createStore({
  running: null as Running | null,
  result: null as CarCheckResult | null,
  /** Whether the result is how the car is now: read in this connection, and
   *  its codes weren't cleared since. */
  current: false,
  /** Why the last scan has no result. */
  problem: null as string | null,
  /** The scans kept of each car, by VIN, newest first. */
  history: load(),
});

/** Keeps a finished scan. The oldest ones make room, but never a car's last. */
function keep(result: CarCheckResult & { vin: string }) {
  const { history } = carCheck.get();
  const next: History = { ...history, [result.vin]: [result, ...(history[result.vin] ?? [])].slice(0, KEPT_PER_CAR) };
  const older = Object.values(next).flatMap((scans) => scans.slice(1)).sort((a, b) => b.at - a.at);
  const room = new Set(older.slice(0, Math.max(0, KEPT - Object.keys(next).length)));
  save(Object.fromEntries(Object.entries(next).map(([vin, scans]) => [vin, scans.filter((one, i) => i === 0 || room.has(one))])));
}

function save(history: History) {
  carCheck.set({ history });
  try {
    localStorage.setItem(KEY, JSON.stringify(history));
  } catch {
    // On screen until the app closes.
  }
}

/** Forgets the scans of one car. */
export function forgetCarCheck(vin: string) {
  const { [vin]: _, ...others } = carCheck.get().history;
  save(others);
  if (carCheck.get().result?.vin === vin) carCheck.set({ result: null });
}

// A result belongs to one car. A new connection may be another one, until the
// VIN says that it's the same.
let wasConnected = false;
connection.subscribe(() => {
  const { connected } = connection.get();
  if (connected === wasConnected) return;
  wasConnected = connected;
  if (connected) carCheck.set({ result: null, current: false, problem: null });
  // The demo's car is gone with it.
  else if (carCheck.get().result?.demo) carCheck.set({ result: null });
});
vehicle.subscribe(() => {
  const vin = vehicle.get().details?.vin;
  if (!vin || connection.get().demo || carCheck.get().running || carCheck.get().result) return;
  const last = carCheck.get().history[vin]?.[0];
  if (last) carCheck.set({ result: last });
});
dtcs.subscribe(() => {
  const { clearOutcome } = dtcs.get();
  if (carCheck.get().current && (clearOutcome === "cleared" || clearOutcome === "partly")) carCheck.set({ current: false });
});

// --------------------------------------------------------------- checking

const answering = () => connection.get().connected && !connection.get().vehicleQuiet;

/** Waits for `finished`. False when the car went away first, the check was
 *  stopped (unless `finish`), or it took too long. */
function until(stores: Pick<Store<object>, "subscribe">[], finished: () => boolean, ms: number, finish = false): Promise<boolean> {
  return new Promise((resolve) => {
    const stops: (() => void)[] = [];
    let over = false;
    const end = (value: boolean) => {
      if (over) return;
      over = true;
      stops.forEach((stop) => stop());
      resolve(value);
    };
    const look = () => {
      if (finished()) end(true);
      else if (!answering() || (!finish && carCheck.get().running?.stopping)) end(false);
    };
    for (const one of [...stores, connection, carCheck]) stops.push(one.subscribe(look));
    const timer = setTimeout(() => end(false), ms);
    stops.push(() => clearTimeout(timer));
    look();
  });
}

interface Read {
  checkEngineLight: boolean | null;
  values: CheckValue[];
  odometers: Odometer[];
  faults: ComputerFaults[];
  stopped: boolean;
}

let run = 0;
/** What came back for the run going on. Undefined: nothing yet. */
const reply = createStore({ read: undefined as Read | null | undefined });

listen<{ run: number; done: number; total: number }>("car-check-progress", ({ run: of, done, total }) => {
  if (of === run) carCheck.set(({ running }) => (running ? { running: { ...running, done, total } } : {}));
});
listen<{ run: number; check: Read | null }>("car-check-result", ({ run: of, check }) => {
  if (of === run) reply.set({ read: check });
});

async function readCodes(): Promise<CarCheckResult["codes"]> {
  const before = dtcs.get().scannedAt;
  if (!dtcs.get().scanning) scan();
  const over = await until([dtcs], () => !dtcs.get().scanning, 120_000);
  const { codes, scannedAt } = dtcs.get();
  if (!over || scannedAt === before) return null;
  return [...codes].sort(byStatusThenCode).map((code) => ({ name: code.name, status: code.status, title: codeTitle(code) }));
}

async function readReadiness(): Promise<CarCheckResult["readiness"]> {
  const before = readiness.get().tests;
  readTests();
  const over = await until([readiness], () => !readiness.get().loading, 20_000);
  const { tests } = readiness.get();
  return over && tests !== before && tests.length > 0 ? tests : null;
}

async function readMonitorTests(): Promise<CarCheckResult["tests"]> {
  const before = monitorTests.get().tests;
  refreshMonitorTests();
  const over = await until([monitorTests], () => !monitorTests.get().loading, 60_000);
  const { tests } = monitorTests.get();
  return over && tests !== before ? tests : null;
}

async function readReadings(mine: number): Promise<Read | null> {
  const { demo } = connection.get();
  // The VIN says which maker's readings to ask for. It comes a few seconds
  // after connecting, and some cars have none.
  if (!demo) await until([vehicle], () => vehicle.get().details !== null, 8_000);
  if (!answering() || carCheck.get().running?.stopping) return null;
  reply.set({ read: undefined });
  emit("car-check", { run: mine, maker: !demo && vehicle.get().details !== null });
  // Stopping it still brings what it has.
  await until([reply], () => reply.get().read !== undefined, 240_000, true);
  return reply.get().read ?? null;
}

// Which computer an address is only holds for the group whose list it is.
const VW_GROUP = /volkswagen|audi|seat|skoda|škoda|cupra|bentley/i;
function nameOf(address: string) {
  const known = address === "7E0" || address === "7E1" || VW_GROUP.test(maker.get().car?.make ?? "");
  return (known && computerName(address)) || `Module ${address}`;
}

const CODE = /\b[PCBU][0-3][0-9A-F]{3}\b/;

/** The engine keeps its codes both ways: those in the scan aren't said twice.
 *  A computer with only those is left out, as "no faults" would be wrong. */
function otherFaults(faults: ComputerFaults[], codes: CarCheckResult["codes"]): ComputerFaults[] {
  const scanned = new Set(codes?.map((code) => code.name));
  const byName = new Map<string, string[]>();
  const repeats = new Set<string>();
  for (const { computer, faults: own } of faults) {
    const name = nameOf(computer);
    const before = byName.get(name) ?? [];
    const fresh = own.filter((fault) => !scanned.has(CODE.exec(fault)?.[0] ?? ""));
    if (own.length > 0 && fresh.length === 0) {
      repeats.add(name);
      continue;
    }
    byName.set(name, [...before, ...fresh.filter((fault) => !before.includes(fault))]);
  }
  return [...byName].map(([computer, own]) => ({ computer, faults: own })).filter((one) => one.faults.length > 0 || !repeats.has(one.computer));
}

export async function startCarCheck() {
  if (carCheck.get().running || !answering() || dtcs.get().clearing) return;
  const mine = ++run;
  const { demo } = connection.get();
  carCheck.set({
    running: { steps: { codes: "waiting", readiness: "waiting", tests: "waiting", readings: "waiting" }, done: 0, total: 0, stopping: false },
    problem: null,
  });

  // Known until the end, also when the car goes away before it.
  let [car, vin] = [null as string | null, null as string | null];
  let asked = 0;
  const step = async <T>(id: StepId, read: () => Promise<T | null>): Promise<T | null> => {
    if (!answering() || carCheck.get().running!.stopping) return null;
    asked++;
    const mark = (state: StepState) => carCheck.set(({ running }) => ({ running: running && { ...running, steps: { ...running.steps, [id]: state } } }));
    mark("running");
    const found = await read();
    mark(found === null ? "no-answer" : "done");
    car = carName() ?? car;
    vin = vehicle.get().details?.vin || vin;
    return found;
  };

  const codes = await step("codes", readCodes);
  const ready = await step("readiness", readReadiness);
  const tests = await step("tests", readMonitorTests);
  const read = await step("readings", () => readReadings(mine));

  const stopped = asked < STEPS.length || Boolean(carCheck.get().running?.stopping) || !answering() || Boolean(read?.stopped);
  if (!codes && !ready && !tests && !read) {
    const why = carCheck.get().running?.stopping ? null : connection.get().connected ? "Your car didn't answer" : "The connection ended before anything was read";
    carCheck.set({ running: null, problem: why });
    return;
  }

  const values = read?.values ?? null;
  // Measured at the plug, for cars that don't say it themselves.
  const plug = graphReadings.get().readings.get("ADAPTER SUPPLY VOLTAGE")?.value ?? null;
  if (values && plug !== null && !values.some((one) => one.id === "obd.01.42")) values.push({ id: "adapter.voltage", name: "Adapter supply voltage", value: plug, unit: "V" });

  const result: CarCheckResult = {
    at: Date.now(),
    car,
    vin: demo ? null : vin,
    demo,
    stopped,
    codes,
    light: read?.checkEngineLight ?? null,
    readiness: ready,
    tests,
    values,
    odometers: (read?.odometers ?? []).map((one) => ({ ...one, computer: one.computer && nameOf(one.computer) })),
    faults: otherFaults(read?.faults ?? [], codes),
    changes: [],
    comparedWith: null,
  };
  if (result.vin) {
    const before = carCheck.get().history[result.vin]?.[0];
    if (before) {
      result.changes = changesSince(before, result, settings.get().values.unitPreferences);
      result.comparedWith = before.at;
    }
    // One that ended early would leave the next with little to compare.
    if (!stopped) keep({ ...result, vin: result.vin });
  }
  carCheck.set({ running: null, result, current: true });
  if (!stopped && ui.get().screen !== "home") {
    notify({ key: "car-check", kind: "done", text: "Quick scan finished.", action: { label: "View", run: () => goToScreen("home") } });
  }
}

/** Ends after what is being asked right now, and keeps what it has. */
export function stopCarCheck() {
  const { running } = carCheck.get();
  if (!running || running.stopping) return;
  emit("stop-car-check");
  carCheck.set({ running: { ...running, stopping: true } });
}

export function saveCarCheck(result: CarCheckResult) {
  return saveFile({
    title: "Save quick scan",
    defaultPath: "quick_scan.txt",
    filters: [{ name: "Report (text)", extensions: ["txt"] }],
    what: "the report",
    saved: "Report saved.",
    content: () => carCheckReport(result, settings.get().values.unitPreferences),
  });
}
