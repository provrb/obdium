// Values in blocks, from the older computers of Volkswagens and their
// relatives. There are thousands a car could have, so the backend
// (backend/src/blocks.rs) doesn't list them. Their ids say all there is to
// know: which computer, which block and which place in it. The same goes for
// what those computers say about themselves and the faults they have stored.

import { NAMED } from "./blockNames";
import type { Confidence, MakerReading } from "./maker";

const ID = /^mfr\.200-2([0-9A-F]{2})\.21([0-9A-F]{2})\.(\d+)-24$/;
/** Who a computer is (1A 9B, a text at a byte, in bits), and its faults. */
const TEXT = /^mfr\.200-2([0-9A-F]{2})\.(1A9B|1802FF00)\.(\d+)-0$/;
const TEXTS: Record<string, [string, string]> = {
  "1A9B.0": ["Part number", "Identification"],
  "1A9B.96": ["Software version", "Identification"],
  "1A9B.208": ["Component", "Identification"],
  "1802FF00.0": ["Stored faults", "Faults"],
};

/** The computers asked for blocks, by their number (backend/src/blocks.rs).
 *  Each has the name the newer way of asking gives it, so a computer reached
 *  both ways shows once. */
export const BLOCK_COMPUTERS: Record<string, string> = {
  "01": "Engine",
  "02": "Transmission",
  "03": "Brakes & stability",
  "08": "Climate",
  "09": "Body electrics",
  "15": "Airbag",
  "16": "Steering wheel",
  "17": "Instruments",
  "19": "Gateway",
  "22": "All-wheel drive",
  "25": "Immobilizer",
  "36": "Driver's seat",
  "37": "Navigation",
  "42": "Driver's door",
  "44": "Steering",
  "46": "Comfort",
  "52": "Passenger's door",
  "53": "Parking brake",
  "55": "Headlight range",
  "56": "Radio",
  "5F": "Infotainment",
  "62": "Rear left door",
  "65": "Tyre pressure",
  "69": "Trailer",
  "6C": "Rear camera",
  "72": "Rear right door",
  "76": "Parking aid",
  "77": "Phone",
};

export const isBlock = (id: string) => ID.test(id) || TEXT.test(id);
/** A value in a measuring block, not who a computer is or its faults. */
export const isMeasured = (id: string) => ID.test(id);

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
/** "Plain" for a value with no unit: a count, a state or a text. */
export const kindOf = (unit: string) => (unit ? KINDS.find(([, units]) => units.includes(unit))?.[0] ?? null : "Plain");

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

/** Names learned on this car (state/learn.ts), by reading id. Learning
 *  leaves out any a published name overrules, so those left stand. */
let learned: Record<string, string> = {};
export function setLearned(names: Record<string, string>) {
  learned = names;
}

/** What each computer said about itself, by its number: part number (no
 *  spaces) and component name. */
let idents: Record<string, { part: string; component: string }> = {};
/** Takes the texts the computers sent, by reading id. */
export function setIdents(texts: Record<string, string>) {
  idents = {};
  for (const [id, text] of Object.entries(texts)) {
    const [, computer, code, first] = TEXT.exec(id) ?? [];
    if (code !== "1A9B") continue;
    const ident = (idents[computer] ??= { part: "", component: "" });
    if (first === "0") ident.part = text.replace(/\s+/g, "").toUpperCase();
    if (first === "208") ident.component = text;
  }
}

/** How the part numbers of the group's diesel engine computers start: the
 *  TDI and SDI engines from the late 1990s on. */
const DIESEL_PARTS = ["028", "038", "03G", "03L", "03P", "045", "04L", "057", "059", "070", "074"];
/** What their component names say: Bosch EDC, Siemens PPD, Delphi DCM. */
const DIESEL_NAME = /\b(EDC|PPD|DCM|TDI|SDI)/i;

/** The engine computer says it runs a diesel. The published engine layout is
 *  for petrol engines, so it isn't used for one. */
function diesel() {
  const engine = idents["01"];
  if (!engine) return false;
  return DIESEL_PARTS.some((start) => engine.part.startsWith(start)) || DIESEL_NAME.test(engine.component);
}

/** The published names for a computer's block, if they hold for it. */
function named(computer: string, block: number) {
  if (computer === "01" && diesel()) return undefined;
  return NAMED[computer]?.[block];
}

/** A heading for a block: its number, and what its group is about if known. */
function heading(computer: string, block: number) {
  // Shown under the computer's name, so the number is enough
  if (computer !== "01" || diesel()) return `Block ${block}`;
  const topic = TOPICS.find(([first, last]) => block >= first && block <= last)?.[2];
  return topic ? `Block ${block} · ${topic}` : `Block ${block}`;
}

/** The value's published name, if one of its layouts is of this kind. */
function knownName(computer: string, block: number, place: number, unit: string) {
  const kind = kindOf(unit);
  return named(computer, block)?.values[place - 1]?.find(([, mustBe]) => mustBe === kind)?.[0] ?? null;
}

/** How sure a published name is: seen on a computer like this one, only
 *  published, or published nowhere. */
function trust(computer: string, block: number, place: number): Confidence {
  const { sources, seen, family } = named(computer, block)!;
  if (!sources.length) return "unconfirmed";
  const part = idents[computer]?.part ?? "";
  const like = family === null || family.some((start) => part.startsWith(start));
  return seen.includes(place) && like ? "confirmed" : "other-model";
}

/** For state/learn.ts: a value's published name of this kind, and whether it
 *  was seen on a computer like this one. Place counts from 1. */
export function publishedOf(computer: string, block: number, place: number, kind: string) {
  const name = named(computer, block)?.values[place - 1]?.find(([, mustBe]) => mustBe === kind)?.[0] ?? null;
  return { name, seen: name !== null && trust(computer, block, place) === "confirmed" };
}

/** Its published name, else what kind of value it is. */
function nameOf(computer: string, block: number, place: number, unit: string) {
  const kind = kindOf(unit);
  return knownName(computer, block, place, unit) ?? (kind && kind !== "Plain" ? `${kind}, value ${place}` : `Value ${place}`);
}

/** The reading an id stands for. The unit came with its last value. */
export function blockReading(id: string, unit: string): MakerReading | null {
  const text = TEXT.exec(id);
  if (text) {
    const [, computer, code, first] = text;
    const [name, system] = TEXTS[`${code}.${first}`] ?? [];
    if (!name || !BLOCK_COMPUTERS[computer]) return null;
    return {
      id, name, system, unit: "", decimals: 0, low: null, high: null, states: null, confidence: "confirmed",
      technical: `${computer} ${code.match(/../g)!.join(" ")}`,
      request: -1,
    };
  }
  const [, computer, code, first] = ID.exec(id) ?? [];
  if (!computer || !BLOCK_COMPUTERS[computer]) return null;
  const block = parseInt(code, 16);
  const place = Number(first) / 24 + 1;
  // A name from a published layout that nobody checked on a car like this
  // says so, as a reading from another model does. One published nowhere
  // says it is not confirmed. A name made from the unit is only what it says.
  const published = knownName(computer, block, place, unit) !== null;
  const mine = learned[id];
  return {
    id,
    name: mine ?? nameOf(computer, block, place, unit),
    system: heading(computer, block),
    unit,
    decimals: 2,
    low: null,
    high: null,
    states: null,
    confidence: mine ? "learned" : published ? trust(computer, block, place) : "confirmed",
    technical: `${computer} 21 ${code}`,
    request: -1,
  };
}

/** In the order of their blocks. */
export function blockReadings(ids: Iterable<string>, unitOf: (id: string) => string): MakerReading[] {
  // Who it is and its faults before its blocks
  const place = (id: string) => {
    const text = TEXT.exec(id);
    if (text) return parseInt(text[1], 16) * 1e6 + (text[2] === "1A9B" ? 0 : 500) + Number(text[3]) / 1e3;
    const [, computer, code, first] = ID.exec(id)!;
    return parseInt(computer, 16) * 1e6 + (parseInt(code, 16) + 1) * 1e3 + Number(first);
  };
  return [...new Set(ids)]
    .filter(isBlock)
    .sort((a, b) => place(a) - place(b))
    .map((id) => blockReading(id, unitOf(id))!);
}
