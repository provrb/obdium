// Values in blocks, from the older computers of Volkswagens and their
// relatives. There are thousands a car could have, so the backend
// (backend/src/blocks.rs) doesn't list them. Their ids say all there is to
// know: which computer, which block and which place in it.

import type { MakerReading } from "./maker";

const ID = /^mfr\.200-20([12])\.21([0-9A-F]{2})\.(\d+)-24$/;

export const isBlock = (id: string) => ID.test(id);

/** What kind of value a unit says it is. Units in either system, since the
 *  values come converted to the reader's. */
const KINDS: [string, string[]][] = [
  ["Speed", ["RPM"]],
  ["Temperature", ["°C", "°F"]],
  ["Percentage", ["%"]],
  ["Voltage", ["V"]],
  ["Pressure", ["kPa", "psi", "bar"]],
  ["Time", ["ms", "s"]],
  ["Air flow", ["g/s"]],
  ["Road speed", ["km/h", "mph"]],
  ["Angle", ["°"]],
  ["Current", ["A"]],
  ["Resistance", ["Ω"]],
  ["Distance", ["mm", "km", "mi"]],
  ["Torque", ["Nm"]],
  ["Fuel or air per stroke", ["mg/stroke"]],
  ["Fuel flow", ["L/h", "gal/h"]],
  ["Volume", ["L", "gal"]],
  ["Power", ["kW"]],
  ["Charge", ["Ah"]],
  ["Turn rate", ["°/s"]],
  ["Acceleration", ["m/s²"]],
];
const kindOf = (unit: string) => KINDS.find(([, units]) => units.includes(unit))?.[0] ?? null;

/** What the groups of an engine's blocks are about, as Ross-Tech lists them
 *  for the group's petrol engines (ross-tech.com/vag-com/m_blocks). */
const TOPICS: [number, number, string][] = [
  [1, 9, "General engine data"],
  [10, 19, "Ignition and misfires"],
  [20, 29, "Knock control"],
  [30, 49, "Mixture, oxygen sensors and catalytic converter"],
  [50, 59, "Idle speed"],
  [60, 69, "Throttle"],
  [70, 79, "Emissions (EVAP, secondary air, EGR)"],
  [80, 85, "Computer identification"],
  [90, 98, "Camshafts and intake manifold"],
  [101, 109, "Fuel injection"],
  [110, 119, "Load and boost"],
  [120, 129, "Talking to other computers"],
  [130, 137, "Engine cooling"],
];

/** Values whose meaning is published, with the kind they must be, so a list
 *  for another engine can't name a value that isn't what it says. Engine
 *  group 1 is the same on the group's petrol engines, and a 2013 Golf's
 *  matched the standard readings. Gearbox group 5: Ross-Tech's fluid check
 *  for automatic gearboxes (ross-tech.com/vag-com/cars/autotrans.html). */
const KNOWN: Record<string, Record<number, [string, string][]>> = {
  1: {
    1: [["Engine speed", "Speed"], ["Coolant temperature", "Temperature"], ["Lambda correction", "Percentage"]],
    2: [["Engine speed", "Speed"], ["Engine load", "Percentage"], ["Injection time", "Time"], ["Air mass", "Air flow"]],
  },
  2: {
    5: [["Gearbox fluid temperature", "Temperature"]],
  },
};

/** A heading for a block: its number, and what its group is about if known. */
function heading(computer: string, block: number) {
  if (computer !== "1") return `Gearbox block ${block}`;
  const topic = TOPICS.find(([first, last]) => block >= first && block <= last)?.[2];
  return topic ? `Block ${block} · ${topic}` : `Block ${block}`;
}

/** The value's name: its published one if its kind agrees, else its kind. */
function nameOf(computer: string, block: number, place: number, unit: string) {
  const kind = kindOf(unit);
  const [known, mustBe] = KNOWN[computer]?.[block]?.[place - 1] ?? [];
  if (known && kind === mustBe) return known;
  return kind ? `${kind}, value ${place}` : `Value ${place}`;
}

/** The reading an id stands for. The unit came with its last value. */
export function blockReading(id: string, unit: string): MakerReading | null {
  const [, computer, code, first] = ID.exec(id) ?? [];
  if (!computer) return null;
  const block = parseInt(code, 16);
  return {
    id,
    name: nameOf(computer, block, Number(first) / 24 + 1, unit),
    system: heading(computer, block),
    unit,
    decimals: 2,
    low: null,
    high: null,
    states: null,
    confidence: "confirmed",
    technical: `0${computer} 21 ${code}`,
    request: -1,
  };
}

/** In the order of their blocks. */
export function blockReadings(ids: Iterable<string>, unitOf: (id: string) => string): MakerReading[] {
  const place = (id: string) => {
    const [, computer, code, first] = ID.exec(id)!;
    return Number(computer) * 1e6 + parseInt(code, 16) * 1e3 + Number(first);
  };
  return [...new Set(ids)]
    .filter(isBlock)
    .sort((a, b) => place(a) - place(b))
    .map((id) => blockReading(id, unitOf(id))!);
}
