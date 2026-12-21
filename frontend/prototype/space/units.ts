// A reading's usual range is written in its standard unit (km/h, °C, kPa).
// The backend sends values in the units chosen in Preferences, so a dial's
// ends have to follow. The factors are the backend's (scalar.rs).

import type { UnitPreferences } from "../../src/state/settings";

/** Units as they are written. Live data's cards get them in capitals, so
 *  that is how the backend sends them: "KM/H", "KPA". */
const WRITTEN = new Map(
  ["km/h", "mph", "km", "m", "mi", "ft", "°C", "°F", "Nm", "ft-lb", "kPa", "Pa", "psi", "L/h", "gal/h", "rpm", "g/s", "kg/s", "V", "mA", "s", "h", "mins", "ppm", "mg/stroke"].map((unit) => [unit.toUpperCase(), unit]),
);
/** Maker readings come as their makers write them; an unknown unit stays. */
export const written = (unit: string) => WRITTEN.get(unit.trim().toUpperCase()) ?? unit.trim();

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

/** The unit chosen in Preferences for a reading in this standard unit. */
export function preferredUnit(standard: string, chosen: UnitPreferences): string {
  const by: Record<string, string> = {
    "km/h": chosen.speed,
    km: chosen.distance,
    "°C": chosen.temperature,
    Nm: chosen.torque,
    kPa: chosen.pressure,
    "L/h": chosen.flowRate,
  };
  return PREFERRED[by[standard]] ?? standard;
}

/** The international mile, exactly. */
const KM_PER_MILE = 1.609344;

const FROM_STANDARD: Record<string, [factor: number, offset: number]> = {
  "km/h>mph": [1 / KM_PER_MILE, 0],
  "km>m": [1000, 0],
  "km>mi": [1 / KM_PER_MILE, 0],
  "km>ft": [1000 / 0.3048, 0],
  "°C>°F": [1.8, 32],
  "Nm>ft-lb": [0.73756, 0],
  "kPa>psi": [1 / 6.895, 0],
  "kPa>Pa": [1000, 0],
  "L/h>gal/h": [0.264172, 0],
};

/** A value in its standard unit, in the unit shown. */
export function toShown(value: number, standard: string, shown: string) {
  const [factor, offset] = FROM_STANDARD[`${standard}>${shown}`] ?? [1, 0];
  return value * factor + offset;
}

/** A value typed in the unit shown, in its standard unit. */
export function toStandard(value: number, standard: string, shown: string) {
  const [factor, offset] = FROM_STANDARD[`${standard}>${shown}`] ?? [1, 0];
  return (value - offset) / factor;
}

/** An end of a range without a tail of decimals: 149.16 is 149, 0.725 is 0.73. */
export function tidy(value: number) {
  const size = Math.abs(value);
  const digits = size >= 100 ? 0 : size >= 10 ? 1 : 2;
  return Number(value.toFixed(digits)) + 0;
}

/** The ends of a dial or bar, in the unit shown. `own` is what the person
 *  set, in the standard unit; without it the reading's usual range. */
export function shownRange(source: { unit: string; range: [number, number] }, unit: string, own?: { min?: number; max?: number }): [number, number] {
  const set = own?.min !== undefined && own?.max !== undefined && own.min < own.max;
  const [low, high] = set ? [own.min!, own.max!] : source.range;
  const ends: [number, number] = [tidy(toShown(low, source.unit, unit)), tidy(toShown(high, source.unit, unit))];
  // A round number is easier to read on a dial: 149 mph is 150.
  if (!set && unit !== source.unit && Math.abs(ends[1]) >= 20) ends[1] = Math.ceil(ends[1] / 10) * 10;
  return ends;
}
