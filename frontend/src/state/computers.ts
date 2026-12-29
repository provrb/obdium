// Groups a car's maker readings by the computer that answers them: the address at the start of
// a reading's `technical` ("7E0 22 1940" -> 7E0, "01 21 03" -> 01). A few are reached two
// ways, such as the engine over the standard protocol (7E0) and over VW's own (01); those show
// as one.

import { BLOCK_COMPUTERS } from "./blocks";
import type { CarReadings, MakerReading } from "./maker";

/** One way OBDium reaches a computer: where it asks, and in what language. */
export interface Way {
  address: string;
  protocol: string;
}

export interface Computer {
  key: string;
  name: string;
  addresses: string[];
  ways: Way[];
  readings: MakerReading[];
  /** How many of its readings the car answered when last checked. */
  answered: number;
}

/** Two addresses with the same name are the same computer, reached two ways. */
const NAMES: Record<string, string> = {
  ...BLOCK_COMPUTERS,
  "7E0": "Engine",
  "7E1": "Transmission",
  "714": "Instruments",
  "715": "Airbag",
  "746": "Climate",
  "710": "Gateway",
  "70E": "Body electrics",
  "712": "Steering",
  "713": "Brakes & stability",
  "70F": "Tyre pressure",
  "767": "Parking brake",
  "773": "Radio",
};

/** Honda's and Acura's, by the two digits that change in "18DA28F1". Other makes give some
 *  of these to other computers. */
const HONDA: Record<string, string> = {
  "0B": "Shifter",
  "0E": "Engine",
  "10": "Engine",
  "11": "Engine",
  "1D": "Transmission",
  "1E": "Transmission",
  "26": "Tyre pressure",
  "28": "Brakes & stability",
  "2A": "Brake booster",
  "2B": "Brake booster",
  "30": "Steering",
  "53": "Airbag",
  "60": "Instruments",
  "61": "Head-up display",
  "B0": "Radar",
  "B5": "Front camera",
  "EF": "Gateway",
};

export const isHonda = (make?: string) => make === "Honda" || make === "Acura";

export function computerName(address: string, make?: string): string | null {
  const wide = isHonda(make) ? /^18DA(..)F1$/.exec(address) : null;
  return (wide ? HONDA[wide[1]] : NAMES[address]) ?? null;
}

const addressOf = (reading: MakerReading) => reading.technical.trim().split(/\s+/)[0].split("-")[0];

/** What a request's service says about the language it's in. */
const PROTOCOLS: Record<string, string> = { "22": "UDS", "19": "UDS", "21": "VW TP 2.0", "1A": "VW TP 2.0", "18": "VW TP 2.0" };
const protocolOf = (reading: MakerReading) => {
  const service = reading.technical.trim().split(/\s+/)[1] ?? "";
  return PROTOCOLS[service] ?? `Service ${service}`;
};

/** The system most of these readings belong to, to name an unknown computer. */
function topSystem(readings: MakerReading[]): string | null {
  const count = new Map<string, number>();
  for (const r of readings) count.set(r.system, (count.get(r.system) ?? 0) + 1);
  let best: string | null = null;
  let most = 0;
  for (const [system, n] of count) if (n > most) ((most = n), (best = system));
  return best;
}

export function computersOf(car: CarReadings | null, answered: Set<string> | null): Computer[] {
  if (!car) return [];
  const byKey = new Map<string, { known: boolean; computer: Computer }>();
  for (const reading of car.readings) {
    const address = addressOf(reading);
    const name = computerName(address, car.make);
    const key = name ? `name:${name}` : `addr:${address}`;
    let entry = byKey.get(key);
    if (!entry) {
      entry = { known: Boolean(name), computer: { key, name: name ?? address, addresses: [], ways: [], readings: [], answered: 0 } };
      byKey.set(key, entry);
    }
    if (!entry.computer.addresses.includes(address)) {
      entry.computer.addresses.push(address);
      entry.computer.ways.push({ address, protocol: protocolOf(reading) });
    }
    entry.computer.readings.push(reading);
  }
  const computers: Computer[] = [];
  for (const { known, computer } of byKey.values()) {
    if (!known) computer.name = topSystem(computer.readings) ?? computer.addresses[0];
    computer.answered = answered ? computer.readings.filter((r) => answered.has(r.id)).length : 0;
    computers.push(computer);
  }
  return computers.sort((a, b) => Number(b.answered > 0) - Number(a.answered > 0) || a.name.localeCompare(b.name));
}
