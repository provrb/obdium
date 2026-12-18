// Alerts: a limit on a reading, and saying so when it's crossed. Checked on
// every reading as it arrives, whatever screen is open. Kept on this computer,
// never part of a Space. An alert only tells you; it never does anything to
// the car.

import { createStore } from "../../src/lib/store";
import { connection } from "../../src/state/connection";
import { onScreen } from "../../src/state/demand";
import { notifications, notify } from "../../src/state/notifications";
import { settings } from "../../src/state/settings";
import { listen } from "../../src/tauri";
import { duration, mark, momentText } from "./markers";
import { formatValue, sourceForLegacy, sourceInfo, type SourceInfo } from "./sources";
import { tidy, toShown, toStandard, written } from "./units";
import { samplesOf, unitOf } from "./telemetry";

export interface Alert {
  id: string;
  source: string;
  /** For a maker reading this car doesn't have. */
  name: string;
  unit: string;
  above: boolean;
  /** In the reading's standard unit. */
  limit: number;
  /** A car's id (cars.ts), or null for every car. */
  car: string | null;
  on: boolean;
}

const KEY = "obdium.alerts";
export const MAX_ALERTS = 50;

function load(): Alert[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    if (Array.isArray(saved)) return saved.filter((one) => one && typeof one.id === "string" && typeof one.source === "string" && Number.isFinite(one.limit));
  } catch {
    // Starts empty.
  }
  return [];
}

interface Crossing {
  /** When it was crossed, and the furthest it has been past the limit. */
  since: number;
  worst: number;
}

export const alerts = createStore({
  list: load(),
  /** Past their limit now, by id. */
  over: new Map<string, Crossing>(),
});

let car: string | null = null;

// ------------------------------------------------------------------ units

const PREFERRED: Record<string, string> = {
  KilometersPerHour: "km/h",
  MilesPerHour: "mph",
  Meters: "m",
  Kilometers: "km",
  Miles: "mi",
  Feet: "ft",
  Celsius: "°C",
  Fahrenheit: "°F",
  NewtonMeters: "Nm",
  FootPounds: "ft-lb",
  Pascal: "Pa",
  KiloPascal: "kPa",
  PSI: "psi",
  LitresPerHour: "L/h",
  GallonsPerHour: "gal/h",
};

/** The unit a reading is shown in: as it last came, or as Preferences says. */
export function shownUnit(source: Pick<SourceInfo, "id" | "unit">): string {
  if (samplesOf(source.id).length) return unitOf(source.id);
  const { speed, distance, temperature, torque, pressure, flowRate } = settings.get().values.unitPreferences;
  const by: Record<string, string> = { "km/h": speed, km: distance, "°C": temperature, Nm: torque, kPa: pressure, "L/h": flowRate };
  return PREFERRED[by[source.unit]] ?? source.unit;
}

export const alertSource = (alert: Alert) => sourceInfo(alert.source);
export const alertName = (alert: Alert) => alertSource(alert)?.name ?? alert.name;

/** "above 110 °C" */
export function limitText(alert: Alert) {
  const unit = shownUnit({ id: alert.source, unit: alert.unit });
  return `${alert.above ? "above" : "below"} ${tidy(toShown(alert.limit, alert.unit, unit)).toLocaleString()}${unit && ` ${unit}`}`;
}

// --------------------------------------------------------------- the list

const applies = (alert: Alert) => alert.on && (alert.car === null || alert.car === car);

/** The car is asked for these whatever is open. */
function ask() {
  const sources = [...new Set(alerts.get().list.filter(applies).map((alert) => alert.source))];
  if (sources.join() !== onScreen.get().alerts.join()) onScreen.set({ alerts: sources });
}

function save(list: Alert[]) {
  alerts.set({ list });
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    // They last until the app closes.
  }
  ask();
}

export function saveAlert(alert: Alert) {
  const { list } = alerts.get();
  // A new limit starts over.
  clear(alert.id);
  save(list.some((one) => one.id === alert.id) ? list.map((one) => (one.id === alert.id ? alert : one)) : [...list, alert].slice(0, MAX_ALERTS));
}

export function removeAlert(id: string) {
  clear(id);
  save(alerts.get().list.filter((alert) => alert.id !== id));
}

/** Alerts for one car go when it's forgotten. */
export function removeAlertsFor(carId: string) {
  for (const alert of alerts.get().list) if (alert.car === carId) removeAlert(alert.id);
}

export function setAlertCar(id: string | null) {
  car = id;
  for (const [alertId] of alerts.get().over) {
    const alert = alerts.get().list.find((one) => one.id === alertId);
    if (!alert || !applies(alert)) clear(alertId);
  }
  ask();
}

// --------------------------------------------------------------- checking

/** Whether a value is past the limit. Coming back takes a little more, so one
 *  sitting on the limit doesn't go off again and again. */
export function isOver(alert: Pick<Alert, "above" | "limit">, value: number, wasOver: boolean, range: [number, number]) {
  const slack = wasOver ? Math.abs(range[1] - range[0]) * 0.01 : 0;
  return alert.above ? value > alert.limit - slack : value < alert.limit + slack;
}

const noticeKey = (id: string) => `alert-${id}`;

function setOver(id: string, crossing: Crossing | null) {
  const over = new Map(alerts.get().over);
  if (crossing) over.set(id, crossing);
  else over.delete(id);
  alerts.set({ over });
}

function clear(id: string) {
  if (alerts.get().over.has(id)) setOver(id, null);
}

function amount(source: SourceInfo, standard: number) {
  const unit = shownUnit(source);
  return `${formatValue(source, toShown(standard, source.unit, unit), unit)}${unit && ` ${unit}`}`;
}

function started(alert: Alert, source: SourceInfo, value: number) {
  const t = performance.now();
  setOver(alert.id, { since: t, worst: value });
  const what = `${source.name} is ${limitText(alert)}.`;
  notify({ key: noticeKey(alert.id), kind: "problem", text: what, why: `At ${momentText(t)} it was ${amount(source, value)}.` });
  mark(`${source.name} ${limitText(alert)}`, t);
}

/** Back inside the limit, or nothing more to go by. */
function ended(alert: Alert, source: SourceInfo, crossing: Crossing, normal: boolean) {
  setOver(alert.id, null);
  // Closed while it was going on: it has been seen.
  if (!notifications.get().items.some((notice) => notice.key === noticeKey(alert.id))) return;
  const furthest = `${alert.above ? "Highest" : "Lowest"} ${amount(source, crossing.worst)}`;
  notify({
    key: noticeKey(alert.id),
    kind: "problem",
    text: `${source.name} went ${limitText(alert)}.`,
    why: normal
      ? `At ${momentText(crossing.since)}, for ${duration(performance.now() - crossing.since)}. ${furthest}. It's back within the limit.`
      : `At ${momentText(crossing.since)}, until the connection ended. ${furthest}.`,
  });
}

listen<{ name: string; value: number; unit: string }>("update-card", ({ name, value, unit }) => {
  if (!alerts.get().list.length || !connection.get().connected) return;
  const source = sourceForLegacy(name ?? "");
  // No answer says nothing about the limit, either way.
  if (!source || !Number.isFinite(value) || (unit ?? "").trim().toUpperCase() === "NO DATA") return;
  const standard = toStandard(value, source.unit, written(unit ?? ""));
  for (const alert of alerts.get().list) {
    if (alert.source !== source.id || !applies(alert)) continue;
    const crossing = alerts.get().over.get(alert.id);
    const over = isOver(alert, standard, crossing !== undefined, source.range);
    if (over && !crossing) started(alert, source, standard);
    else if (!over && crossing) ended(alert, source, crossing, true);
    else if (crossing && (alert.above ? standard > crossing.worst : standard < crossing.worst)) setOver(alert.id, { ...crossing, worst: standard });
  }
});

connection.subscribe(() => {
  if (connection.get().connected) return;
  for (const [id, crossing] of alerts.get().over) {
    const alert = alerts.get().list.find((one) => one.id === id);
    const source = alert && alertSource(alert);
    if (alert && source) ended(alert, source, crossing, false);
    else clear(id);
  }
});

ask();

/** Whether this value, as shown, is past a limit set for it. For colouring it
 *  on widgets, also in a recording. */
export function pastLimit(source: SourceInfo, value: number, unit: string, forCar: string | null = car) {
  return alerts.get().list.some(
    (alert) => alert.on && alert.source === source.id && (alert.car === null || alert.car === forCar) && isOver(alert, toStandard(value, source.unit, unit), false, source.range),
  );
}
