// What OBDium is saying to the car while a check runs, in plain words, and
// what the car says back: "Engine, who are you?" "07K 906 055 CL". Like
// someone dubbing the sound of a dial-up modem. The backend says what each
// request was (backend/src/bridge/chatter.rs); the words are made here.

import { createStore } from "../lib/store";
import { listen } from "../tauri";
import { computerName, computersOf } from "./computers";
import { maker, type CarReadings } from "./maker";

/** What was just asked, and how it went, as the backend tells it. */
export interface Said {
  /** The computer's address: "7E0", or "01" for one spoken to the VW way. */
  to: string;
  ask: "who" | "faults" | "block" | "reading";
  block?: number | null;
  reading?: string | null;
  outcome: "answered" | "refused" | "silent";
  /** What it said, short: only for who it is and its faults. */
  text?: string | null;
}

export interface Exchange {
  id: number;
  /** OBDium's line */
  asked: string;
  /** The car's */
  heard: string;
  outcome: Said["outcome"];
  /** The car's line is what it said, word for word. */
  exact: boolean;
}

/** How many exchanges are kept to show. */
export const KEPT = 3;

/** "Oil temperature" reads as "oil temperature" mid-sentence, but "ABS pump"
 *  stays as it is. */
const midSentence = (words: string) => (/^[A-Z][a-z]/.test(words) ? words[0].toLowerCase() + words.slice(1) : words);

/** Computers the app has no name for go by what their readings are about,
 *  as on the Computers screen. */
let names: { car: CarReadings | null; byAddress: Map<string, string> } = { car: null, byAddress: new Map() };
function nameOf(address: string): string {
  const known = computerName(address);
  if (known) return known;
  const { car } = maker.get();
  if (names.car !== car) {
    const byAddress = new Map(computersOf(car, null).flatMap((computer) => computer.addresses.map((one) => [one, computer.name] as const)));
    names = { car, byAddress };
  }
  return names.byAddress.get(address) ?? `Computer ${address}`;
}

export function askedLine({ to, ask, block, reading }: Said): string {
  const name = nameOf(to);
  switch (ask) {
    case "who":
      return `${name}, who are you?`;
    case "faults":
      return `${name}, any faults?`;
    case "block":
      return block != null ? `${name}, block ${block}?` : `${name}, your values?`;
    case "reading": {
      if (!reading) return `${name}, a reading?`;
      // "Engine, engine oil temperature?" says the engine twice.
      const own = reading.toLowerCase().startsWith(`${name.toLowerCase()} `) ? reading.slice(name.length + 1) : reading;
      return `${name}, ${midSentence(own)}?`;
    }
  }
}

export function heardLine({ outcome, text }: Said): string {
  if (outcome === "silent") return "(no answer)";
  if (outcome === "refused") return "Don't have that";
  return text || "Here it is";
}

let next = 0;

/** The exchanges after this one is heard: the newest last. */
export function heard(lines: Exchange[], said: Said): Exchange[] {
  const exact = said.outcome === "answered" && Boolean(said.text);
  const line = { id: ++next, asked: askedLine(said), heard: heardLine(said), outcome: said.outcome, exact };
  return [...lines, line].slice(-KEPT);
}

export const chatter = createStore<{ lines: Exchange[] }>({ lines: [] });

listen<{ said?: Said | null; finished?: boolean }>("maker-check", ({ said, finished }) => {
  if (finished || !said || !maker.get().check) return;
  chatter.set(({ lines }) => ({ lines: heard(lines, said) }));
});

// A new check starts a new conversation.
let checking = false;
maker.subscribe(() => {
  const now = Boolean(maker.get().check);
  if (now && !checking) chatter.set({ lines: [] });
  checking = now;
});
