// Finds a car's tire pressures among its maker readings. There is no standard
// one, and every maker words and measures it differently.

import type { SourceInfo } from "./sources";

export type Wheel = "fl" | "fr" | "rl" | "rr";

export const WHEELS: { key: Wheel; name: string }[] = [
  { key: "fl", name: "Front left" },
  { key: "fr", name: "Front right" },
  { key: "rl", name: "Rear left" },
  { key: "rr", name: "Rear right" },
];

const IN_KPA: Record<string, number> = { kpa: 1, bar: 100, psi: 6.895 };

/** Also readings about the pressure: limits, warnings, what it should be. */
const NOT_THE_PRESSURE = /set point|specified|warning|valid|diffusion|alert|indicator|spare|inner|, set \d|monitor|slot|leakage/;

/** The name without what tells two of the same name apart: "(750 22 1234) #2". */
const plain = (name: string) => name.toLowerCase().replace(/ \([^)]*\)/g, "").replace(/ #\d+$/, "");

const isPressure = (source: SourceInfo) => {
  const name = plain(source.name);
  return /tire|wheel/.test(name) && /pressure/.test(name) && !NOT_THE_PRESSURE.test(name) && source.unit.toLowerCase() in IN_KPA && !source.states;
};

/** Which wheel a reading names. Null for "wheel 1": makers count from
 *  different corners, so a guess could point at the wrong tire. */
export function wheelOf(source: SourceInfo): Wheel | null {
  if (!isPressure(source)) return null;
  const name = plain(source.name);
  const end = /\bfront\b/.test(name) ? "f" : /\brear\b/.test(name) ? "r" : null;
  const side = /\bleft\b/.test(name) ? "l" : /\bright\b/.test(name) ? "r" : null;
  return end && side ? (`${end}${side}` as Wheel) : null;
}

/** One reading per wheel. `any`: there are tire pressures at all, even if
 *  they don't say which wheel. */
export function tireSources(from: SourceInfo[]) {
  const found = from.filter(isPressure).map((source) => ({ source, wheel: wheelOf(source), asked: `${source.id.split(".")[1]} ${source.unit}` }));
  // Some cars have several sets. Prefer one that has all four wheels.
  const covers = (asked: string) => new Set(found.filter((f) => f.asked === asked && f.wheel).map((f) => f.wheel)).size;
  const adjusted = (source: SourceInfo) => Number(/altitude/i.test(source.name));
  const ranked = found.filter((f) => f.wheel).sort((a, b) => covers(b.asked) - covers(a.asked) || adjusted(a.source) - adjusted(b.source));
  const wheels: Partial<Record<Wheel, SourceInfo>> = {};
  for (const { source, wheel } of ranked) wheels[wheel!] ??= source;
  return { wheels, any: found.length > 0 };
}

export const pressureUnit = (preference: string) => (/psi/i.test(preference) ? "psi" : "kPa");

/** The four pressures as text in the unit chosen in Preferences, or null
 *  where there is none. */
export function tirePressures(read: ({ value: number | null; unit: string } | null)[], unit: "psi" | "kPa"): (string | null)[] {
  const kpa = read.map((wheel) => {
    const factor = wheel && IN_KPA[wheel.unit.toLowerCase()];
    if (!factor || wheel.value === null) return null;
    const value = wheel.value * factor;
    // Past anything a tire holds: the sensor's way of saying nothing.
    return value < 0 || value > 1500 ? null : value;
  });
  // Nothing at every wheel is sensors asleep, not four flat tires.
  if (kpa.every((value) => !value)) return kpa.map(() => null);
  return kpa.map((value) => value === null ? null : unit === "psi" ? (value / IN_KPA.psi).toFixed(1) : value.toFixed(0));
}
